Add-Type @"
using System;
using System.Runtime.InteropServices;
public class Frame {
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]static extern IntPtr FindWindowEx(IntPtr parent,IntPtr after,string name,string title);
 [DllImport("user32.dll")]static extern int GetWindowThreadProcessId(IntPtr w,out int pid);
 public static IntPtr ForProcess(int expected){
  IntPtr w=IntPtr.Zero;
  while((w=FindWindowEx(IntPtr.Zero,w,"BedrockFrame",null))!=IntPtr.Zero){
   int pid; GetWindowThreadProcessId(w,out pid);
   if(pid==expected && GetDlgItem(w,10)!=IntPtr.Zero)return w;
  }
  return IntPtr.Zero;
 }
[DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr h,int id);
[DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr SendMessage(IntPtr h,int msg,IntPtr wp,string data);
[DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h,int msg,int wp,int lp);
}
"@
