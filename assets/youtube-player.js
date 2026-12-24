(() => {
    const installed = Symbol.for('bedrock.youtube.player');
    if (window[installed]) return;
    let player, accelerated, previousRate, clicked;
    const skipSelector = [
        'button.ytp-skip-ad-button', 'button.ytp-ad-skip-button',
        'button.ytp-ad-skip-button-modern', 'button.ytp-ad-skip-button-slot'
    ].join(',');
    const marker = '.ytp-ad-player-overlay, .ytp-ad-text, .ytp-ad-preview-container, .ytp-ad-badge, .ytp-ad-duration-remaining';
    const visible = node => node.checkVisibility({visibilityProperty:true, opacityProperty:true});

    function restore() {
        const video = accelerated;
        accelerated = undefined;
        if (video && video.playbackRate === 8) video.playbackRate = previousRate;
    }

    function update() {
        const active = player?.classList.contains('ad-showing') && player.isConnected;
        if (!active) {
            adChanges.disconnect();
            clicked = undefined;
            restore();
            return;
        }
        adChanges.observe(player, {subtree:true, childList:true, attributes:true,
            attributeFilter:['class','style','hidden','disabled','aria-disabled']});
        const button = Array.from(player.querySelectorAll(skipSelector)).find(b =>
            !b.disabled && b.getAttribute('aria-disabled') !== 'true' &&
            !b.closest('a,form,[hidden],[aria-hidden=true]') && visible(b));
        if (button && clicked !== button) {
            clicked = button;
            button.click();
            return;
        }
        if (!button) clicked = undefined;
        const video = player.querySelector('video.html5-main-video');
        if (video !== accelerated) restore();
        if (!video || video.ended || !(video.duration > 0 && video.duration <= 300) ||
            !Array.from(player.querySelectorAll(marker)).some(visible)) {
            restore();
            return;
        }
        if (!accelerated && video.playbackRate < 8) {
            previousRate = video.playbackRate;
            accelerated = video;
            video.playbackRate = 8;
        }
    }

    const adChanges = new MutationObserver(update);
    const state = new MutationObserver(update);
    function attach() {
        const next = document.getElementById('movie_player');
        if (next !== player) {
            state.disconnect();
            adChanges.disconnect();
            restore();
            clicked = undefined;
            player = next;
            if (player) state.observe(player, {attributes:true, attributeFilter:['class']});
        }
        update();
    }
    window[installed] = attach;
    document.addEventListener('yt-navigate-finish', attach);
    document.addEventListener('DOMContentLoaded', attach, {once:true});
    document.addEventListener('playing', attach, true);
    document.addEventListener('loadedmetadata', attach, true);
    document.addEventListener('emptied', restore, true);
    window.addEventListener('pagehide', () => {
        state.disconnect();
        adChanges.disconnect();
        restore();
        player = undefined;
    });
    window.addEventListener('pageshow', attach);
    attach();
})();
