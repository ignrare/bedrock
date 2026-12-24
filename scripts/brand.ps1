param([string]$Exe)
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot
$rc=Get-ChildItem "${env:ProgramFiles(x86)}/Windows Kits/10/bin/*/x64/rc.exe"|Select-Object -Last 1
Push-Location "$root/assets"
try {
 & $rc.FullName /nologo /fo "$root/target/bedrock.res" bedrock.rc
 if($LASTEXITCODE){throw 'Resource compilation failed'}
}finally{Pop-Location}
if(!('BedrockResources' -as [type])){
Add-Type @"
using System;
using System.Runtime.InteropServices;
using System.IO;
public static class BedrockResources {
 [DllImport("kernel32",CharSet=CharSet.Unicode)] static extern IntPtr BeginUpdateResource(string name,bool erase);
 [DllImport("kernel32",CharSet=CharSet.Unicode)] static extern bool UpdateResource(IntPtr file,IntPtr type,IntPtr id,ushort lang,byte[] data,int length);
 [DllImport("kernel32",CharSet=CharSet.Unicode)] static extern bool EndUpdateResource(IntPtr file,bool cancel);
 public static void Apply(string path,byte[] res){
   var f=BeginUpdateResource(path,false);
   if(f==IntPtr.Zero) throw new IOException("Cannot open packaged bootstrap");
   bool cancel=true;
   try{
     for(int i=0;i<res.Length;){
       int len=BitConverter.ToInt32(res,i),header=BitConverter.ToInt32(res,i+4);
       int type=BitConverter.ToUInt16(res,i+10),id=BitConverter.ToUInt16(res,i+14);
       if(header<32 || len<0)throw new IOException("Invalid resource");
       if(len>0){
         if(type!=3 && type!=14 && type!=16)throw new IOException("Unexpected resource");
         byte[] data=new byte[len];Array.Copy(res,i+header,data,0,len);
         if(!UpdateResource(f,(IntPtr)type,(IntPtr)id,1033,data,len))throw new IOException("Resource update failed");
       }
       i=(i+header+len+3)&~3;
     }
     cancel=false;
   }finally{if(!EndUpdateResource(f,cancel))throw new IOException("Resource commit failed");}
 }
}
"@
}
[BedrockResources]::Apply($Exe,[IO.File]::ReadAllBytes("$root/target/bedrock.res"))
if((Get-Item $Exe).VersionInfo.FileDescription -ne 'Bedrock Browser'){throw 'Branding verification failed'}
