$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot
$bin="$root/target/release"
$out="$root/dist/Bedrock"
$pin=Get-Content "$root/engine/manifests/windows64.json" -Raw | ConvertFrom-Json
if((Get-Content "$bin/archive.json" -Raw|ConvertFrom-Json).name -ne $pin.archive){throw 'Wrong CEF archive'}
foreach($entry in $pin.files.PSObject.Properties){
    if((Get-FileHash "$bin/$($entry.Name)").Hash -ne $entry.Value){throw "Unexpected $($entry.Name)"}
}
New-Item -ItemType Directory -Force $out | Out-Null
Copy-Item "$bin/bootstrap.exe" "$out/Bedrock.exe"
Copy-Item "$root/engine/CEF-LICENSE.txt" $out
foreach($file in 'private-guard.exe','bedrock.dll','libcef.dll','chrome_elf.dll','d3dcompiler_47.dll','dxcompiler.dll','vk_swiftshader.dll','vulkan-1.dll','chrome_100_percent.pak','chrome_200_percent.pak','resources.pak','v8_context_snapshot.bin','icudtl.dat','vk_swiftshader_icd.json','archive.json','CREDITS.html','locales'){
    Copy-Item "$bin/$file" $out -Recurse -Force
}
Copy-Item "$root/assets/Material-LICENSE.txt" $out
Copy-Item "$root/assets/EasyList-NOTICE.txt" $out
& "$PSScriptRoot/brand.ps1" "$out/Bedrock.exe"
& "$PSScriptRoot/package-ubol.ps1"
