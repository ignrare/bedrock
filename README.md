so this is bedrock, a browser, made it cuz i just hate having brave going near 2gb ram usage, this current version of bedrock isnt the best it can be, its still chromium based so not too optimized, but the browser itself is made in rust so i guess that was interesting, my goal was to get better numbers on bedrock than on brave, and oy kid did i get.

also this browser was made for max performance while still looking semi decent so i wouldnt throw up when looking at it or looking at its resource usage, so dont expect a flashy looking browser

also if u wonder why the release is in 1 commit, well because its not really hard to make a browser i js made it interesting for myself to make it in rust since i havent done that before, but i had experience with browser making so i was done with it pretty fast in a couple of days, and if ur wondering why the release has +55k lines, thats because 49k of them are for the adblocker which kinda doesnt work

so, here are the benchmarks:

Brave:
- idle, 1 blank page: 0% - 0,5% cpu usage, 277mb - 320mb ram usage
- discord opened and logged in, yt with video running, roblox opened in web: constant 2% cpu usage, 1,740gb - 1,831gb ram usage
- 15 blank pages: 0% - 0,3% cpu usage, 750mb - 780mb ram usage

Bedrock:
- idle, 1 blank page: fixed 0% cpu usage, fixed 2,3mb ram usage
- discord opened and logged in, yt with video running, roblox opened in web: 0,5% - 2% cpu usage, 1,45gb ram usage while everything loads, and then goes down to 1gb fixed, same with cpu to below 1% after loaded
- 15 blank pages: fixed 0% cpu usage and 2,3mb fixed ram usage
- around 40 blank pages: still 0% cpu usage and 2,3mb fixed ram usage although cpu usage may spike up to 0,1% - 1,2% while loading if u spam create them

i only benchmarked it against a DEBLOATED brave since that was what i used for years now and i had enough, this is still far from bedrock's full potential since the engine is still chromium based which is poorly optimized, so i just wanted to release this version of the browser if anyone stumbles upon it and wants less resource usage, and when ur reading this theres a good chance that i already started rewriting chromium, im going to rewrite it incrementally and commit each update and show benchmarks if theres a meaningful difference, or not, ill decide, after the rewritten chromium is done, ill likely start my very own search engine

if u got questions/suggestions:
Discord: ignarmani

<img width="1919" height="1048" alt="image" src="https://github.com/user-attachments/assets/80679f5e-c5f7-4325-a010-5ca2a3f54de8" />

this is how it looks, nothing fancy but gets the job done, below this will come the new updates, which will first be a chrome webstore integration since i forgot to implement that, also theres a built in adblocker which only sometimes work so yeah gl

also here are build instructions:

requirements:
- windows 10 or 11 (idk if i plan on adding multi platform support)
- rust stable (msvc toolchain)
- visual studio 2022/25 build tools w/ desktop development c++
- windows sdk
- cmake
- Ninja
- Git

how to build:

open a x64 dev powershell and run:

- git clone https://github.com/ignrare/bedrock.git
- cd bedrock
- .\build.ps1

the build script automaticly downloads the pinned CEF binaries and ublock origin lite (yes), compiles bedrock and packages the application, dont be surprised, first build may take several minutes

how to run  it:

.\dist\Bedrock\Bedrock.exe

keep the entire dist/Bedrock dir together, the executable requires its accompanying libs and resources

running tests:

- cargo test --workspace --release --locked
- .\scripts\smoke.ps1

thats all
