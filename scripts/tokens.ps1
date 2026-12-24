param([int]$ParentId)
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class TokenCheck {
 [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
 [DllImport("advapi32.dll")] static extern bool OpenProcessToken(IntPtr h,uint access,out IntPtr t);
 [DllImport("advapi32.dll")] static extern bool IsTokenRestricted(IntPtr t);
 [DllImport("advapi32.dll")] static extern bool GetTokenInformation(IntPtr t,int kind,IntPtr data,int n,out int used);
 [DllImport("advapi32.dll")] static extern IntPtr GetSidSubAuthority(IntPtr sid,uint index);
 public static int Level(IntPtr h) {
    IntPtr t;
    if(!OpenProcessToken(h,8,out t)) throw new Exception("Cannot read token");
    IntPtr p=Marshal.AllocHGlobal(256);
    try {
        int n;
        if(!IsTokenRestricted(t) || !GetTokenInformation(t,25,p,256,out n)) throw new Exception("Expected readable restricted renderer token");
        return Marshal.ReadInt32(GetSidSubAuthority(Marshal.ReadIntPtr(p),0));
    } finally {Marshal.FreeHGlobal(p);CloseHandle(t);}
 }
}
"@
$renderers=@(Get-CimInstance Win32_Process -Filter "ParentProcessId=$ParentId" | Where-Object CommandLine -Match '\-\-type=renderer')
if(!$renderers.Count){throw 'No renderer'}
foreach($r in $renderers){
    if($r.CommandLine -match '--no-sandbox'){throw 'Sandbox disabled'}
    $level=[TokenCheck]::Level((Get-Process -Id $r.ProcessId).Handle)
    if($level -gt 4096){throw 'Renderer above low integrity'}
    [pscustomobject]@{Renderer=$r.ProcessId;Restricted=$true;Integrity=$level}
}
