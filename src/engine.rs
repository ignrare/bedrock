use crate::ui;
use cef::*;
use navigation::runtime::{BrowserSurface, Capability, Runtime};
use navigation::{BrowserEngine, Destination};
use std::cell::{Cell, RefCell};

thread_local! {
    static EXTENSION: Cell<Option<bool>> = const { Cell::new(None) };
    static CONTEXT: RefCell<Option<RequestContext>> = const { RefCell::new(None) };
}

#[derive(Clone)]
pub struct Page(Browser);
impl Page {
    pub fn history(&self) -> (bool, bool) {
        (self.0.can_go_back() != 0, self.0.can_go_forward() != 0)
    }
    pub fn mute(&self) -> bool {
        self.0.host().is_some_and(|h| {
            let v = h.is_audio_muted() == 0;
            h.set_audio_muted(v as i32);
            v
        })
    }
    pub fn find(&self, text: &str, next: bool, forward: bool) {
        if let Some(h) = self.0.host() {
            if text.is_empty() {
                h.stop_finding(1)
            } else {
                h.find(Some(&CefString::from(text)), forward as i32, 0, next as i32)
            }
        }
    }
    pub fn tools(&self, id: i32) {
        if let Some(h) = self.0.host() {
            match id {
                50 => h.set_zoom_level(h.zoom_level() + 1.),
                51 => h.set_zoom_level(h.zoom_level() - 1.),
                _ => h.set_zoom_level(0.),
            }
        }
    }

    pub fn id(&self) -> i32 {
        self.0.identifier()
    }
    pub fn visible(&self, show: bool) {
        if let Some(host) = self.0.host() {
            ui::show_child(host.window_handle().0 as usize, show);
            host.set_focus(show as i32);
        }
    }
    pub fn close(&self) {
        if let Some(host) = self.0.host() {
            host.close_browser(0)
        }
    }
    pub fn finish_close(&self) {
        if let Some(host) = self.0.host() {
            ui::destroy_child(host.window_handle().0 as usize)
        }
    }
}
impl BrowserEngine for Page {
    type Error = &'static str;
    fn navigate(&self, dest: &Destination) -> Result<(), Self::Error> {
        let frame = self.0.main_frame().ok_or("Missing main frame")?;
        frame.load_url(Some(&CefString::from(dest.address())));
        Ok(())
    }
    fn back(&self) -> Result<(), Self::Error> {
        self.0.go_back();
        Ok(())
    }
    fn forward(&self) -> Result<(), Self::Error> {
        self.0.go_forward();
        Ok(())
    }
    fn reload(&self) -> Result<(), Self::Error> {
        self.0.reload();
        Ok(())
    }
    fn stop(&self) -> Result<(), Self::Error> {
        self.0.stop_load();
        Ok(())
    }
}

impl BrowserSurface for Page {
    fn resize(&self, rect: [i32; 4]) {
        if let Some(host) = self.0.host() {
            ui::move_child(host.window_handle().0 as usize, rect)
        }
    }
    fn can_close(&self) -> bool {
        self.0.host().is_none_or(|h| h.try_close_browser() != 0)
    }
}

wrap_display_handler! {
    struct Location {}
    impl DisplayHandler {
        fn on_title_change(&self,browser:Option<&mut Browser>,title:Option<&CefString>){
            if let (Some(b),Some(t))=(browser,title){ui::tab_title(b.identifier(),&t.to_string())}
        }
        fn on_address_change(&self,_browser:Option<&mut Browser>,frame:Option<&mut Frame>,url:Option<&CefString>){
            if frame.is_some_and(|f| f.is_main()!=0) {
                if let (Some(b),Some(url))=(_browser,url){ui::address(b.identifier(),url.to_string());}
            }
        }
    }
}
fn web_target(url: Option<&CefString>) -> Option<Destination> {
    let url = url?.to_string();
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return None;
    }
    Destination::parse(&url)
}
fn link(url: Option<&CefString>, disposition: WindowOpenDisposition, gesture: i32) -> i32 {
    let background = disposition == WindowOpenDisposition::NEW_BACKGROUND_TAB;
    if !background && disposition != WindowOpenDisposition::NEW_FOREGROUND_TAB {
        return 0;
    }
    if gesture != 0 {
        if let Some(target) = web_target(url) {
            ui::queue_link(target, background)
        }
    }
    1
}
static BLOCK_ADS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
pub fn set_adblock(enabled: bool) {
    if EXTENSION.get().is_none() {
        BLOCK_ADS.store(enabled, std::sync::atomic::Ordering::Relaxed);
    }
}
pub fn extension_mode() -> Option<bool> {
    EXTENSION.get()
}
fn extension_path() -> Option<String> {
    let path = std::env::current_exe().ok()?.with_file_name("ubol");
    let text = path.to_str()?;
    if text.contains(',') || !path.join("manifest.json").is_file() {
        return None;
    }
    Some(text.to_owned())
}

wrap_resource_request_handler! {
    struct BlockedAd {}
    impl ResourceRequestHandler {
        fn on_before_resource_load(&self,_browser:Option<&mut Browser>,_frame:Option<&mut Frame>,_request:Option<&mut Request>,_callback:Option<&mut Callback>)->ReturnValue{
            ReturnValue::CANCEL
        }
    }
}
wrap_request_handler! {
    struct Requests {}
    impl RequestHandler {
        fn resource_request_handler(&self,_browser:Option<&mut Browser>,_frame:Option<&mut Frame>,request:Option<&mut Request>,_navigation:i32,download:i32,_initiator:Option<&CefString>,_disable:Option<&mut i32>)->Option<ResourceRequestHandler>{
            if download!=0 || !BLOCK_ADS.load(std::sync::atomic::Ordering::Relaxed){return None}
            let request=request?;
            if request.resource_type()==ResourceType::MAIN_FRAME{return None}
            let url=CefString::from(&request.url()).to_string();
            navigation::adblock::blocks(&url).then(BlockedAd::new)
        }
        fn on_open_urlfrom_tab(&self,_b:Option<&mut Browser>,_f:Option<&mut Frame>,url:Option<&CefString>,disposition:WindowOpenDisposition,gesture:i32)->i32{
            link(url,disposition,gesture)
        }
        fn on_render_process_terminated(&self,_browser:Option<&mut Browser>,_status:TerminationStatus,_code:i32,_detail:Option<&CefString>){
            if let Some(b)=_browser{ui::tab_title(b.identifier(),"Page stopped - reload to retry");}
        }
    }
}
wrap_life_span_handler! {
    struct Lifetime {}
    impl LifeSpanHandler {
        fn on_before_popup(&self,_b:Option<&mut Browser>,_f:Option<&mut Frame>,_id:i32,_url:Option<&CefString>,_name:Option<&CefString>,_disposition:WindowOpenDisposition,_gesture:i32,_features:Option<&PopupFeatures>,_info:Option<&mut WindowInfo>,_client:Option<&mut Option<Client>>,_settings:Option<&mut BrowserSettings>,_extra:Option<&mut Option<DictionaryValue>>,_access:Option<&mut i32>)->i32{link(_url,_disposition,_gesture);1}
        fn do_close(&self,browser:Option<&mut Browser>)->i32{
            if let Some(b)=browser{ui::request_teardown(b.identifier());}
            1
        }
        fn on_before_close(&self,browser:Option<&mut Browser>){
            if let Some(b)=browser{ui::closed(b.identifier());}
        }
    }
}
wrap_keyboard_handler! {
    struct Shortcuts {}
    impl KeyboardHandler {
        fn on_pre_key_event(&self, _browser:Option<&mut Browser>, event:Option<&KeyEvent>,
            _os:Option<&mut sys::MSG>, _shortcut:Option<&mut i32>)->i32 {
            if let Some(key)=event {
                if key.type_ == KeyEventType::RAWKEYDOWN {
                    return ui::shortcut(key.windows_key_code) as i32;
                }
            }
            0
        }
    }
}
fn filter_document(frame: &Frame) {
    let native = BLOCK_ADS.load(std::sync::atomic::Ordering::Relaxed);
    if !native && extension_mode() != Some(true) {
        return;
    }
    let url = CefString::from(&frame.url()).to_string();
    if !navigation::adblock::youtube_document(&url) {
        return;
    }
    macro_rules! youtube_script {
        ($asset:literal) => {
            concat!(r"if (/^https:\/\/(?:(?:www\.|m\.|music\.)?youtube\.com|www\.youtube-nocookie\.com)$/.test(location.origin)) {",
                "\n",include_str!($asset),"\n}")
        };
    }
    frame.execute_java_script(
        Some(&CefString::from(youtube_script!(
            "../assets/youtube-player.js"
        ))),
        None,
        1,
    );
    if native {
        frame.execute_java_script(
            Some(&CefString::from(youtube_script!("../assets/youtube.js"))),
            None,
            1,
        );
    }
}

wrap_load_handler! {
    struct Load {}
    impl LoadHandler{
        fn on_load_start(&self,_browser:Option<&mut Browser>,frame:Option<&mut Frame>,_transition:TransitionType){
            if let Some(frame)=frame{filter_document(frame)}
        }
        fn on_loading_state_change(&self,browser:Option<&mut Browser>,busy:i32,back:i32,forward:i32){
            if let Some(b)=browser{ui::state(b.identifier(),busy!=0,back!=0,forward!=0)}
        }
    }
}
wrap_download_handler! {
    struct Downloads {}
    impl DownloadHandler {
        fn can_download(&self,_browser:Option<&mut Browser>,url:Option<&CefString>,method:Option<&CefString>)->i32{
            (method.is_some_and(|m|m.to_string()=="GET") && web_target(url).is_some()) as i32
        }
        fn on_before_download(&self,_browser:Option<&mut Browser>,_item:Option<&mut DownloadItem>,_name:Option<&CefString>,callback:Option<&mut BeforeDownloadCallback>)->i32{
            if let Some(callback)=callback{callback.cont(Some(&CefString::default()),1);return 1}
            0
        }
        fn on_download_updated(&self,_browser:Option<&mut Browser>,item:Option<&mut DownloadItem>,_callback:Option<&mut DownloadItemCallback>){
            if let Some(item)=item.filter(|d|d.is_valid()!=0){
                let status=if item.is_complete()!=0{"Complete"}else if item.is_canceled()!=0{"Canceled"}else if item.is_interrupted()!=0{"Interrupted"}else{"Receiving"};
                let name=CefString::from(&item.suggested_file_name()).to_string();
                let path=CefString::from(&item.full_path()).to_string();
                let file=std::path::Path::new(&path).file_name().and_then(|n|n.to_str()).unwrap_or(&name);
                ui::download(item.id(),status,item.received_bytes(),file);
            }
        }
    }
}
wrap_client! {
    struct Handlers {}
    impl Client {
        fn download_handler(&self)->Option<DownloadHandler>{Some(Downloads::new())}
        fn load_handler(&self)->Option<LoadHandler>{Some(Load::new())}
        fn keyboard_handler(&self)->Option<KeyboardHandler>{Some(Shortcuts::new())}
        fn life_span_handler(&self)->Option<LifeSpanHandler>{Some(Lifetime::new())}
        fn display_handler(&self)->Option<DisplayHandler>{Some(Location::new())}
        fn request_handler(&self)->Option<RequestHandler>{Some(Requests::new())}
    }
}

wrap_app! {
    struct BedrockApp { path: String }
    impl App {
        fn on_before_command_line_processing(&self,process_type:Option<&CefString>,cmd:Option<&mut CommandLine>){
            if process_type.is_some_and(|s|!s.to_string().is_empty()){return}
            if let Some(cmd)=cmd {
                cmd.append_switch_with_value(Some(&CefString::from("load-extension")),Some(&CefString::from(self.path.as_str())));
            }
        }
    }
}

pub struct CefRuntime<'a> {
    pub args: &'a MainArgs,
    pub sandbox: *mut u8,
    pub private: bool,
}
impl Runtime for CefRuntime<'_> {
    type Surface = usize;
    fn capabilities(&self) -> &'static [Capability] {
        &[
            Capability::NativeChild,
            Capability::PrivateContext,
            Capability::MainFrameLocation,
            Capability::RendererFailure,
        ]
    }
    fn run(self, parent: usize, dest: Destination) -> i32 {
        let Self {
            args,
            sandbox,
            private,
        } = self;
        let Some(base) = std::env::var_os("LOCALAPPDATA") else {
            return 2;
        };
        let root = if private {
            let Ok(path) = private_root() else { return 13 };
            path
        } else {
            std::path::PathBuf::from(base).join("Bedrock").join("CEF")
        };
        let Some(path) = root.to_str() else { return 2 };
        let settings = Settings {
            root_cache_path: CefString::from(path),
            cache_path: if private {
                CefString::default()
            } else {
                CefString::from(format!("{path}\\Default").as_str())
            },
            log_severity: LogSeverity::DISABLE,
            command_line_args_disabled: 1,
            no_sandbox: 0,
            ..Default::default()
        };
        let mut app = if private {
            None
        } else {
            extension_path().and_then(|path| {
                let enabled = BLOCK_ADS.swap(false, std::sync::atomic::Ordering::Relaxed);
                EXTENSION.set(Some(enabled));
                enabled.then(|| BedrockApp::new(path))
            })
        };
        if initialize(Some(args), Some(&settings), app.as_mut(), sandbox) != 1 {
            return 3;
        }
        let result = self.browse(parent, dest);
        shutdown();
        result
    }
}
impl CefRuntime<'_> {
    fn browse(&self, parent: usize, dest: Destination) -> i32 {
        let Some(mut global) = request_context_get_global_context() else {
            return 10;
        };
        let context = if self.private {
            let Some(ctx) =
                request_context_create_context(Some(&RequestContextSettings::default()), None)
            else {
                return 11;
            };
            if ctx.is_global() != 0
                || ctx.is_sharing_with(Some(&mut global)) != 0
                || !CefString::from(&ctx.cache_path()).to_string().is_empty()
            {
                return 12;
            }
            ctx
        } else {
            global
        };
        CONTEXT.set(Some(context));
        let result = if create(parent, &dest) {
            run_message_loop();
            0
        } else {
            4
        };
        CONTEXT.take();
        result
    }
}
pub fn ready() -> bool {
    CONTEXT.with_borrow(Option::is_some)
}
pub fn finish() {
    quit_message_loop()
}
pub fn create(parent: usize, dest: &Destination) -> bool {
    let Some(mut context) = CONTEXT.with_borrow(Clone::clone) else {
        return false;
    };
    let [x, y, width, height] = ui::bounds();
    let info = WindowInfo {
        runtime_style: RuntimeStyle::ALLOY,
        ..Default::default()
    }
    .set_as_child(
        sys::HWND(parent as _),
        &Rect {
            x,
            y,
            width,
            height,
        },
    );
    if let Some(browser) = browser_host_create_browser_sync(
        Some(&info),
        Some(&mut Handlers::new()),
        Some(&CefString::from(dest.address())),
        Some(&BrowserSettings::default()),
        None,
        Some(&mut context),
    ) {
        ui::attach(Page(browser), dest.address());
        true
    } else {
        false
    }
}
fn private_root() -> std::io::Result<std::path::PathBuf> {
    use std::{
        io::{BufRead, BufReader},
        os::windows::process::CommandExt,
        process::{Command, Stdio},
    };
    let guard = std::env::current_exe()?.with_file_name("private-guard.exe");
    let child = Command::new(guard)
        .arg(std::process::id().to_string())
        .creation_flags(0x08000000)
        .stdout(Stdio::piped())
        .spawn()?;
    let mut line = String::new();
    let pipe = child.stdout.ok_or(std::io::ErrorKind::BrokenPipe)?;
    BufReader::new(pipe).read_line(&mut line)?;
    let path = std::path::PathBuf::from(line.trim_end());
    if !path.is_absolute() || !path.is_dir() {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    Ok(path)
}
