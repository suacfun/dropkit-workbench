# Run only against the disposable Windows smoke-test instance.
param([int]$AppId,[ValidateSet("open","drop","ok","cancel")][string]$Mode,[string]$FileName)
$ErrorActionPreference="Stop"
Add-Type -AssemblyName System.Windows.Forms
Add-Type -ReferencedAssemblies System.Windows.Forms,System.Drawing -TypeDefinition @'
using System;
using System.Drawing;
using System.Collections.Generic;
using System.Windows.Forms;
using System.Runtime.InteropServices;
using System.Text;
public class InputFixture {
  [ComVisible(true),InterfaceType(ComInterfaceType.InterfaceIsIUnknown),Guid("00000121-0000-0000-C000-000000000046")]
  public interface IDropSource {
    [PreserveSig]int QueryContinueDrag([MarshalAs(UnmanagedType.Bool)]bool esc,uint key);
    [PreserveSig]int GiveFeedback(uint effect);
  }
  [ComVisible(true),ClassInterface(ClassInterfaceType.None)]
  public class Source:IDropSource {
    public Point pt;
    public IntPtr win;
    public int n=0;
    public int QueryContinueDrag(bool esc,uint key){
     if(esc || GetAncestor(WindowFromPoint(Cursor.Position),2)!=win)return 0x40101;
     if(n++>1)return 0x40100;
     Cursor.Position=new Point(pt.X+n,pt.Y);
     return 0;
    }
    public int GiveFeedback(uint effect){ return 0x40102;}
  }
  [DllImport("user32.dll")] static extern IntPtr GetCapture();
  [DllImport("kernel32.dll")] static extern int GetCurrentThreadId();
  [DllImport("user32.dll")] static extern bool PostThreadMessage(int id, uint m,int w,int l);
  [DllImport("ole32.dll")] static extern int OleInitialize(IntPtr pv);
  [DllImport("ole32.dll")] static extern void OleUninitialize();
  [DllImport("ole32.dll")] static extern int DoDragDrop([MarshalAs(UnmanagedType.Interface)]System.Runtime.InteropServices.ComTypes.IDataObject data,[MarshalAs(UnmanagedType.Interface)]IDropSource source,uint ok,out uint effect);
  public delegate bool EnumFn(IntPtr h,IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(EnumFn cb,IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr h,EnumFn cb,IntPtr l);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern int GetWindowThreadProcessId(IntPtr h,out int pid);
  [DllImport("user32.dll")] static extern int GetDlgCtrlID(IntPtr h);
  [DllImport("user32.dll")] static extern int GetClassName(IntPtr h,StringBuilder name,int len);
  [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr SendMessage(IntPtr h,int m,int w,string l);
  [DllImport("user32.dll")] static extern bool PostMessage(IntPtr h,int m,int w,int l);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h,out Bounds b);
  [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(Point pt);
  [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr h,int flag);
  [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr h,int n);
  [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern bool BringWindowToTop(IntPtr h);
  [DllImport("user32.dll")] static extern bool AttachThreadInput(int a,int b,bool c);
  [DllImport("user32.dll")] static extern IntPtr SetFocus(IntPtr h);
  [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr h,IntPtr after,int x,int y,int cx,int cy,uint flags);
  [StructLayout(LayoutKind.Sequential)] struct Bounds{public int l,t,r,b;}
  static string ClassOf(IntPtr h){var s=new StringBuilder(200);GetClassName(h,s,200);return s.ToString();}
  public static void Send(int pid,string mode,string file) {
    IntPtr win=IntPtr.Zero;
    for(int i=0;i<50 && win==IntPtr.Zero;i++) {
      EnumWindows((h,l)=>{int id;GetWindowThreadProcessId(h,out id);if(id==pid && IsWindowVisible(h) && ClassOf(h)==(mode=="drop"?"Tauri Window":"#32770"))win=h;return true;},IntPtr.Zero);
      System.Threading.Thread.Sleep(80);
    }
    if(win==IntPtr.Zero)throw new Exception("DropKit test window missing");
    if(mode!="drop"){
      if(mode=="open"){
        IntPtr edit=IntPtr.Zero;
        EnumChildWindows(win,(h,l)=>{if(ClassOf(h)=="Edit" && GetDlgCtrlID(h)==1148 && IsWindowVisible(h))edit=h;return true;},IntPtr.Zero);
        if(edit==IntPtr.Zero)throw new Exception("Filename field missing");
        SendMessage(edit,12,0,file);
      }
      PostMessage(win,273,mode=="cancel"?2:1,0);
      return;
    }
    // A fullscreen browser or a terminal may sit above a freshly spawned app.
    // Park covering windows for this synthetic drag only, then restore them.
    Bounds b; Point p;
    var parked=new System.Collections.Generic.List<IntPtr>();
    try {
      for(int k=0;k<6;k++){
        GetWindowRect(win,out b);
        p=new Point((b.l+b.r)/2,(b.t+b.b)/2);
        IntPtr cover=GetAncestor(WindowFromPoint(p),2);
        if(cover==win||cover==IntPtr.Zero)break;
        string cc=ClassOf(cover);
        if(cc=="Progman"||cc=="Shell_TrayWnd"||cc=="WorkerW"||cc=="Windows.UI.Core.CoreWindow"||cc=="CEF-OSC-WIDGET")break;
        ShowWindow(cover,6);
        parked.Add(cover);
        System.Threading.Thread.Sleep(250);
      }
      GetWindowRect(win,out b);
      p=new Point((b.l+b.r)/2,(b.t+b.b)/2);
      if(GetAncestor(WindowFromPoint(p),2)!=win)throw new Exception("DropKit test window must be visible");
      Point before=Cursor.Position;
      var data=new DataObject();data.SetData(DataFormats.FileDrop,true,new string[]{file});
      Marshal.ThrowExceptionForHR(OleInitialize(IntPtr.Zero));
      try {
        var src=new Source(){pt=p,win=win};
        try {
          Cursor.Position=p;
          int tid=GetCurrentThreadId();
          var pump=new System.Threading.Thread(()=>{
          for(int j=0;j<10;j++){System.Threading.Thread.Sleep(110); PostThreadMessage(tid,(uint)(j==0?0x200:0x202),j==0?1:0,(p.Y<<16)|p.X);}
          });pump.IsBackground=true;pump.Start();uint effect; int hr=DoDragDrop(data,src,1,out effect);Marshal.ThrowExceptionForHR(hr);if(effect!=1)throw new Exception("Drop rejected");
        }finally{if(Math.Abs(Cursor.Position.X-p.X)<8 && Cursor.Position.Y==p.Y)Cursor.Position=before;}
      }finally{OleUninitialize();}
    }finally{
      foreach(var h in parked) ShowWindow(h,9);
    }
  }
}
'@
if ((Get-Process -Id $AppId).ProcessName -ne 'dropkit') { throw 'Unexpected process' }
[InputFixture]::Send($AppId,$Mode,$FileName)
