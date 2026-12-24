$root=Split-Path $PSScriptRoot
$env:CARGO_HOME="$root\.tools\cargo"
$env:RUSTUP_HOME="$root\.tools\rustup"
$vs=& "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -latest -property installationPath
$env:Path="$env:CARGO_HOME\bin;$vs\Common7\IDE\CommonExtensions\Microsoft\CMake\Ninja;$env:Path"
