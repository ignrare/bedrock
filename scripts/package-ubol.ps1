$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot
$version='2026.1223.54'
$archive="uBOLite_$version.chromium.zip"
$url="https://github.com/uBlockOrigin/uBOL-home/releases/download/$version/$archive"
$hash='23786d6edc047dbb0705bfa23b1abaea564e0569baa8868599f858c35450ebb5'
$zip="$root/target/$archive"
if(!(Test-Path -LiteralPath $zip)){
    Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile $zip
}
if((Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash -ne $hash){throw 'uBO Lite archive digest mismatch'}
Add-Type -AssemblyName System.IO.Compression.FileSystem
$out=[IO.Path]::GetFullPath("$root/dist/Bedrock")
$dir=Join-Path $out 'ubol'
$stage=Join-Path $out "ubol-stage-$([guid]::NewGuid())"
[IO.Compression.ZipFile]::ExtractToDirectory($zip,$stage)
$manifest=Get-Content "$stage/manifest.json" -Raw|ConvertFrom-Json
if($manifest.version -ne $version -or $manifest.manifest_version -ne 3){throw 'Unexpected uBO Lite manifest'}
if(Test-Path -LiteralPath $dir){
    $old=Get-Item -LiteralPath $dir
    if(!$old.PSIsContainer -or ($old.Attributes -band [IO.FileAttributes]::ReparsePoint) -or $old.Parent.FullName -ne $out){
        throw 'Unexpected extension destination'
    }
    $backup=Join-Path $root "target/previous-ubol-$([guid]::NewGuid())"
    Move-Item -LiteralPath $dir -Destination $backup
}
Move-Item -LiteralPath $stage -Destination $dir
Copy-Item "$root/assets/uBOL-NOTICE.txt" $out

