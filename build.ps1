$ErrorActionPreference='Stop'
Push-Location $PSScriptRoot
try {
    if(Test-Path -LiteralPath '.tools/cargo/bin/cargo.exe'){ . ./scripts/dev.ps1 }
    cargo build --release --locked
    if($LASTEXITCODE){throw 'Release build failed'}
    & ./scripts/package.ps1
    Write-Output "$PSScriptRoot/dist/Bedrock/Bedrock.exe"
} finally {
    Pop-Location
}
