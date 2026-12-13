param([switch]$Capture, [switch]$LaunchApps, [switch]$Gpu, [switch]$BackdropProbe, [switch]$BackdropOnly, [switch]$Accessibility, [switch]$PostedHotkey, [switch]$OutsideClick, [switch]$Monitors, [switch]$Desktop, [switch]$Motion, [switch]$ReducedMotion, [switch]$Handoff, [switch]$ClockOnly, [switch]$DetailsOnly, [switch]$MeteorsOnly, [switch]$MixerOnly, [switch]$WinKeyOnly, [ValidateSet('en','es','vi')][string]$Language = 'en', [ValidateSet('System','Light','Dark','Graphite','Porcelain','Linen','Pixel','MaterialUI','Coder','GayMode')][string]$ColorTheme = 'System', [string]$Exe = "$PSScriptRoot\..\dist\Komet.exe")
$ErrorActionPreference = 'Stop'
$clockPattern = '^\d{2}:\d{2}, \d{2}/\d{2}/\d{4}$'
$text=(ConvertFrom-Json @'
{
  "en": {"Search":"Search applications","Admin":"Run as administrator","Location":"Open file location", "Volume":"Volume", "Appearance":"Appearance", "Mode":"Glassmorphism", "Clock":"Show clock", "Radius":"Roundness", "Web":"Search on Google", "Restart":"Restart", "Cancel":"Cancel"},
  "es": {"Search":"Buscar aplicaciones","Admin":"Ejecutar como administrador","Location":"Abrir ubicaci\u00f3n del archivo", "Volume":"Volumen", "Appearance":"Apariencia", "Mode":"Cristal transl\u00facido", "Clock":"Mostrar reloj", "Radius":"Redondez", "Web":"Buscar en Google", "Restart":"Reiniciar", "Cancel":"Cancelar"},
  "vi": {"Search":"T\u00ecm \u1ee9ng d\u1ee5ng","Admin":"Ch\u1ea1y v\u1edbi quy\u1ec1n qu\u1ea3n tr\u1ecb","Location":"M\u1edf v\u1ecb tr\u00ed t\u1ec7p", "Volume":"\u00c2m l\u01b0\u1ee3ng", "Appearance":"Giao di\u1ec7n", "Mode":"K\u00ednh trong m\u1edd", "Clock":"Hi\u1ec7n \u0111\u1ed3ng h\u1ed3", "Radius":"\u0110\u1ed9 bo g\u00f3c", "Web":"T\u00ecm tr\u00ean Google", "Restart":"Kh\u1edfi \u0111\u1ed9ng l\u1ea1i", "Cancel":"H\u1ee7y"}
}
'@).$Language
$blurName = (ConvertFrom-Json '{"en":"Backdrop blur","es":"Desenfoque del fondo","vi":"\u0110\u1ed9 nh\u00f2e n\u1ec1n"}').$Language
Add-Type -AssemblyName System.Drawing,System.Windows.Forms,Accessibility
Add-Type -ReferencedAssemblies System.Windows.Forms,System.Drawing,Accessibility @'
using System;
using System.Runtime.InteropServices;
public sealed class KometPattern : System.Windows.Forms.Form {
    protected override bool ShowWithoutActivation { get { return true; } }
    protected override System.Windows.Forms.CreateParams CreateParams {
        get {
            var parameters = base.CreateParams;
            parameters.ExStyle |= 0x08000000;
            return parameters;
        }
    }
    protected override void OnPaint(System.Windows.Forms.PaintEventArgs args) {
        for(int x=0;x<ClientSize.Width;x+=12) {
            args.Graphics.FillRectangle(x%24==0 ? System.Drawing.Brushes.White : System.Drawing.Brushes.Black,
                x,0,12,ClientSize.Height);
        }
    }
}
public static class KometProbe {
    [StructLayout(LayoutKind.Sequential)] public struct Rect {public int L,T,R,B;}
    [StructLayout(LayoutKind.Sequential)] struct AppBar {public int Size;public IntPtr Hwnd;public uint Callback,Edge;public Rect Bounds;public IntPtr Data;}
    [DllImport("shell32")] static extern UIntPtr SHAppBarMessage(uint message,ref AppBar data);
    public static bool AutoHide() {
        var data=new AppBar {Size=Marshal.SizeOf(typeof(AppBar))};
        return (SHAppBarMessage(4,ref data).ToUInt64() & 1) != 0;
    }
    [StructLayout(LayoutKind.Sequential)] struct Monitor {public int Size;public Rect Bounds,Work;public uint Flags;}
    [DllImport("user32")] static extern IntPtr MonitorFromPoint(Point point,uint fallback);
    [DllImport("user32",CharSet=CharSet.Unicode)] static extern bool GetMonitorInfo(IntPtr monitor,ref Monitor info);
    public static Rect WorkArea(int x,int y) {
        var info=new Monitor {Size=Marshal.SizeOf(typeof(Monitor))};
        if (!GetMonitorInfo(MonitorFromPoint(new Point{X=x,Y=y},2),ref info)) throw new InvalidOperationException("Could not read monitor work area");
        return info.Work;
    }
    delegate bool WindowVisitor(IntPtr hwnd,IntPtr unused);
    [DllImport("user32")] static extern bool EnumWindows(WindowVisitor visitor,IntPtr unused);
    public static IntPtr[] Windows(int[] processes) {
        var handles=new System.Collections.Generic.List<IntPtr>();
        EnumWindows(delegate(IntPtr hwnd,IntPtr unused) {
            uint pid;
            GetWindowThreadProcessId(hwnd,out pid);
            if (Array.IndexOf(processes,(int)pid) >= 0 && IsWindowVisible(hwnd)) handles.Add(hwnd);
            return true;
        },IntPtr.Zero);
        return handles.ToArray();
    }
    [DllImport("user32",CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string c,string title);
    [DllImport("user32",CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr h,IntPtr after,string c,string title);
    [DllImport("user32")] public static extern bool GetWindowRect(IntPtr h,out Rect r);
    [DllImport("user32")] public static extern uint GetDpiForWindow(IntPtr h);
    [DllImport("user32")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32")] public static extern int GetWindowLong(IntPtr h,int i);
    [DllImport("user32",CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr h,System.Text.StringBuilder text,int size);
    [StructLayout(LayoutKind.Sequential)] public struct Point { public int X,Y; }
    [DllImport("user32")] public static extern IntPtr WindowFromPoint(Point point);
    [DllImport("user32")] public static extern bool GetCursorPos(out Point point);
    [DllImport("user32")] public static extern bool SetCursorPos(int x,int y);
    [DllImport("user32")] static extern void mouse_event(uint flags,uint x,uint y,uint data,IntPtr extra);
    public static bool ClickFixture(IntPtr hwnd,int x,int y) {
        var point=new Point{X=x,Y=y};
        if(WindowFromPoint(point)!=hwnd || !SetCursorPos(x,y)) return false;
        mouse_event(2,0,0,0,IntPtr.Zero);
        mouse_event(4,0,0,0,IntPtr.Zero);
        return true;
    }
    [DllImport("user32")] public static extern bool SetWindowPos(IntPtr hwnd,IntPtr after,int x,int y,int w,int h,uint flags);
    [DllImport("user32")] public static extern bool PrintWindow(IntPtr hwnd,IntPtr dc,uint flags);
    [DllImport("user32")] static extern void keybd_event(byte key,byte scan,uint flags,IntPtr extra);
    [DllImport("user32")] public static extern short GetAsyncKeyState(int key);
    public static void TapWin(byte key) {
        foreach (int k in new[] {16, 17, 18, 91, 92})
            if (GetAsyncKeyState(k) < 0) throw new InvalidOperationException("Modifier already held");
        keybd_event(key,key,1,IntPtr.Zero);
        System.Threading.Thread.Sleep(50);
        keybd_event(key,key,3,IntPtr.Zero);
    }
    [StructLayout(LayoutKind.Sequential)] struct GuiThread {
        public int Size,Flags;
        public IntPtr Active,Focus,Capture,MenuOwner,MoveSize,Caret;
        public Rect CaretBounds;
    }
    [DllImport("user32")] static extern bool GetGUIThreadInfo(uint thread,ref GuiThread info);
    public static bool SearchFocused(IntPtr hwnd,IntPtr edit) {
        var gui=new GuiThread {Size=Marshal.SizeOf(typeof(GuiThread))};
        return GetForegroundWindow()==hwnd && GetGUIThreadInfo(0,ref gui) && gui.Focus==edit;
    }
    public static bool InputSpace(IntPtr hwnd,IntPtr edit) {
        if (!SearchFocused(hwnd,edit)) return false;
        keybd_event(32,0x39,0,IntPtr.Zero);
        keybd_event(32,0x39,2,IntPtr.Zero);
        return true;
    }
    public static void Shortcut() {
        keybd_event(0x11,0,0,IntPtr.Zero);
        keybd_event(0x12,0,0,IntPtr.Zero);
        keybd_event(0x7a,0,0,IntPtr.Zero);
        keybd_event(0x7a,0,2,IntPtr.Zero);
        keybd_event(0x12,0,2,IntPtr.Zero);
        keybd_event(0x11,0,2,IntPtr.Zero);
    }
    [DllImport("user32")] public static extern bool PostMessage(IntPtr h,uint msg,IntPtr w,IntPtr l);
    [DllImport("user32",CharSet=CharSet.Unicode)] public static extern IntPtr SendMessage(IntPtr h,uint msg,IntPtr w,string data);
    [DllImport("user32")] public static extern IntPtr SendMessage(IntPtr h,uint msg,IntPtr w,IntPtr l);
    [DllImport("user32")] public static extern uint GetWindowThreadProcessId(IntPtr h,out uint pid);
    [DllImport("dwmapi")] public static extern int DwmGetWindowAttribute(IntPtr h,int a,out int v,int size);
    [DllImport("oleacc")] static extern int AccessibleObjectFromWindow(IntPtr hwnd,uint id,ref Guid iid,[MarshalAs(UnmanagedType.Interface)] out Accessibility.IAccessible value);
    static Accessibility.IAccessible AccessibilityFor(IntPtr hwnd) {
        Guid iid=new Guid("618736e0-3c3d-11cf-810c-00aa00389b71");
        Accessibility.IAccessible value;
        Marshal.ThrowExceptionForHR(AccessibleObjectFromWindow(hwnd,unchecked((uint)-4),ref iid,out value));
        return value;
    }
    public static string[] AccessibleNames(IntPtr hwnd) {
        var value=AccessibilityFor(hwnd);
        try {
            var names=new string[value.accChildCount];
            for(int i=0;i<names.Length;i++) names[i]=value.get_accName(i+1);
            return names;
        } finally { Marshal.ReleaseComObject(value); }
    }
    public static string FocusName(IntPtr hwnd) {
        var value=AccessibilityFor(hwnd);
        try { object focus=value.accFocus; return focus is int ? value.get_accName(focus) : null; }
        finally { Marshal.ReleaseComObject(value); }
    }
    public static string ControlValue(IntPtr hwnd, string name, string newValue) {
        var accessible=AccessibilityFor(hwnd);
        try {
            for(int i=1;i<=accessible.accChildCount;i++) {
                if(accessible.get_accName(i)!=name) continue;
                if(!String.IsNullOrEmpty(newValue)) accessible.set_accValue(i,newValue);
                return accessible.get_accValue(i);
            }
            return null;
        } finally { Marshal.ReleaseComObject(accessible); }
    }
    public static bool InvokeControl(IntPtr hwnd, string name) {
        var accessible=AccessibilityFor(hwnd);
        try {
            for(int i=1;i<=accessible.accChildCount;i++) {
                if(accessible.get_accName(i)!=name) continue;
                accessible.accDoDefaultAction(i);
                return true;
            }
            return false;
        } finally { Marshal.ReleaseComObject(accessible); }
    }
    [DllImport("dwmapi")] public static extern int DwmFlush();
    [DllImport("user32")] static extern int GetWindowRgn(IntPtr hwnd,IntPtr region);
    [DllImport("gdi32")] static extern IntPtr CreateRectRgn(int x,int y,int right,int bottom);
    [DllImport("gdi32")] static extern bool DeleteObject(IntPtr handle);
    [DllImport("gdi32")] static extern bool PtInRegion(IntPtr handle,int x,int y);
    public static bool Inside(IntPtr hwnd,int x,int y) {
        var region=CreateRectRgn(0,0,0,0);
        try {return GetWindowRgn(hwnd,region)>0 && PtInRegion(region,x,y);}
        finally {DeleteObject(region);}
    }
    public static IntPtr Position(int x,int y) {return (IntPtr)((y<<16)|(x&0xffff));}
}
'@
function Wait-For([scriptblock]$Condition, [string]$Failure) {
    $clock=[Diagnostics.Stopwatch]::StartNew()
    do {
        [Windows.Forms.Application]::DoEvents()
        if (& $Condition) { return $clock.Elapsed.TotalMilliseconds }
        Start-Sleep -Milliseconds 2
    } while ($clock.ElapsedMilliseconds -lt 6000)
    throw $Failure
}
function Press($Target,[int]$Key) {
    [void][KometProbe]::PostMessage($Target,0x100,[IntPtr]$Key,[IntPtr]::Zero)
    [void][KometProbe]::PostMessage($Target,0x101,[IntPtr]$Key,[IntPtr]::Zero)
}
function Space($Launcher,$Edit) {
    if (![KometProbe]::InputSpace($Launcher,$Edit)) {
        [void][KometProbe]::PostMessage($Edit,0x102,[IntPtr]32,[IntPtr]1)
    }
}
function Click($Target,[int]$X,[int]$Y) {
    $point=[KometProbe]::Position($X,$Y)
    [void][KometProbe]::PostMessage($Target,0x201,[IntPtr]1,$point)
    [void][KometProbe]::PostMessage($Target,0x202,[IntPtr]::Zero,$point)
}
function Rect($Target) {
    $r=New-Object 'KometProbe+Rect'
    [void][KometProbe]::GetWindowRect($Target,[ref]$r)
    $r
}
function Desktop-State {
    "Auto-hide=$([KometProbe]::AutoHide())"
    foreach ($screen in [Windows.Forms.Screen]::AllScreens) {
        $work=[KometProbe]::WorkArea($screen.Bounds.Left+1,$screen.Bounds.Top+1)
        "$($screen.DeviceName) work $($work.L),$($work.T),$($work.R),$($work.B)"
    }
    foreach ($class in 'Shell_TrayWnd','Shell_SecondaryTrayWnd') {
        $bar=[IntPtr]::Zero
        while (($bar=[KometProbe]::FindWindowEx([IntPtr]::Zero,$bar,$class,$null)) -ne [IntPtr]::Zero) {
            $r=Rect $bar
            "$class $bar visible=$([KometProbe]::IsWindowVisible($bar)) bounds=$($r.L),$($r.T),$($r.R),$($r.B) style=$([KometProbe]::GetWindowLong($bar,-20))"
        }
    }
    $pixelPerch=@(Get-Process -Name pixelperch -ErrorAction SilentlyContinue)
    "PixelPerch processes=$($pixelPerch.Count)"
    if ($pixelPerch.Count) {
        foreach ($window in ([KometProbe]::Windows([int[]]$pixelPerch.Id) | Sort-Object)) {
            $r=Rect $window
            "PixelPerch $window bounds=$($r.L),$($r.T),$($r.R),$($r.B)"
        }
    }
}
function Check-GlassRegion($Target,[int]$SearchHeight) {
    $r=Rect $Target
    $width=$r.R-$r.L
    $height=$r.B-$r.T
    $middle=[int]($width / 2)
    $corner=[int]($SearchHeight / 6)
    if ([KometProbe]::Inside($Target,$corner,1) -or
        [KometProbe]::Inside($Target,($width-$corner-1),($height-2)) -or
        [KometProbe]::Inside($Target,$width,([int]($height / 2))) -or
        [KometProbe]::Inside($Target,$middle,$height) -or
        ![KometProbe]::Inside($Target,$middle,1) -or
        ![KometProbe]::Inside($Target,$middle,($height-2))) {
        throw "Glass region exceeded its bounds or did not keep the pill radius ($width x $height)"
    }
}
function Snapshot($Target,$Name) {
    $r=Rect $Target
    [void][KometProbe]::DwmFlush()
    $bitmap=New-Object Drawing.Bitmap(($r.R-$r.L),($r.B-$r.T))
    $g=[Drawing.Graphics]::FromImage($bitmap)
    try {
        $dc=$g.GetHdc()
        try {
            if (![KometProbe]::PrintWindow($Target,$dc,2)) {throw 'PrintWindow did not capture Komet'}
        } finally {$g.ReleaseHdc($dc)}
        $bitmap.Save((Join-Path $PSScriptRoot "..\dist\$Name"),[Drawing.Imaging.ImageFormat]::Png)
    } finally {$g.Dispose();$bitmap.Dispose()}
}
function Sample-Backdrop($Target) {
    $r=Rect $Target
    [void][KometProbe]::DwmFlush()
    $sample=New-Object Drawing.Bitmap(96,1)
    $g=[Drawing.Graphics]::FromImage($sample)
    try {
        $g.CopyFromScreen($r.L+158,$r.T+103,0,0,$sample.Size)
        $values=for ($i=0;$i -lt $sample.Width;$i++){ $sample.GetPixel($i,0).R }
        $stats=$values | Measure-Object -Minimum -Maximum -Average
        $contrast=$stats.Maximum - $stats.Minimum
        $steepest=0
        for ($i=1; $i -lt $values.Count; $i++) {
            $steepest=[Math]::Max($steepest, [Math]::Abs($values[$i] - $values[$i-1]))
        }
        [pscustomobject]@{
            Contrast=$contrast
            Mean=$stats.Average
            Sharpness=if ($contrast -gt 0) {$steepest / $contrast} else {0}
        }
    } finally {$g.Dispose();$sample.Dispose()}
}
function Sample-Corners([int]$X,[int]$Y,[int]$Width,[int]$Height,[string]$Name) {
    $sample=New-Object Drawing.Bitmap($Width,$Height)
    $g=[Drawing.Graphics]::FromImage($sample)
    try {
        $g.CopyFromScreen($X,$Y,0,0,$sample.Size)
        if ($Name) { $sample.Save((Join-Path $PSScriptRoot "..\dist\$Name"),[Drawing.Imaging.ImageFormat]::Png) }
        $sample.GetPixel(3,3).ToArgb()
        $sample.GetPixel($Width-4,3).ToArgb()
        $sample.GetPixel(3,$Height-4).ToArgb()
        $sample.GetPixel($Width-4,$Height-4).ToArgb()
    } finally {$g.Dispose();$sample.Dispose()}
}
function Check-Mixer($Target) {
    $probe = Join-Path $env:KOMET_DATA 'KometMixerProbe.exe'
    Add-Type -OutputAssembly $probe -OutputType ConsoleApplication @'
using System;
using System.IO;
using System.Media;
using System.Reflection;
using System.Threading;
[assembly: AssemblyTitle("Komet Mixer Probe")]
public static class KometMixerProbe {
    public static void Main(string[] args) {
        using(var release=EventWaitHandle.OpenExisting(args[0]))
        using(var advance=EventWaitHandle.OpenExisting(args[0]+"-advance"))
        using(var ready=EventWaitHandle.OpenExisting(args[0]+"-ready"))
        for(int stage=0;stage<4;stage++)
        using(var wave=new MemoryStream())
        using(var writer=new BinaryWriter(wave)) {
            writer.Write(0x46464952); writer.Write(32036); writer.Write(0x45564157);
            writer.Write(0x20746d66); writer.Write(16); writer.Write((short)1);
            writer.Write((short)1); writer.Write(16000); writer.Write(32000);
            writer.Write((short)2); writer.Write((short)16); writer.Write(0x61746164);
            writer.Write(32000);
            for(int i=0;i<16000;i++)
                writer.Write((short)(stage%2==0 ? 0 : 80*Math.Sin(2*Math.PI*440*i/16000)));
            wave.Position=0;
            using(var player=new SoundPlayer(wave)) {
                player.PlayLooping();
                ready.Set();
                int next=WaitHandle.WaitAny(new WaitHandle[]{release,advance},30000);
                player.Stop();
                if(next!=1) return;
            }
        }
    }
}
'@
    $eventName='Local\KometMixer-' + [Guid]::NewGuid()
    $release=[Threading.EventWaitHandle]::new($false,[Threading.EventResetMode]::ManualReset,$eventName)
    $advance=[Threading.EventWaitHandle]::new($false,[Threading.EventResetMode]::AutoReset,"$eventName-advance")
    $ready=[Threading.EventWaitHandle]::new($false,[Threading.EventResetMode]::AutoReset,"$eventName-ready")
    $fixture=$null
    try {
        $r=Rect $Target
        $scale=[KometProbe]::GetDpiForWindow($Target) / 96
        $x=[int](($r.R-$r.L)-110*$scale)
        $y=[int](31*$scale)
        $bar=$r.B-$r.T
        Click $Target $x $y
        [void](Wait-For {$r=Rect $Target; ($r.B-$r.T) -gt ($bar+35*$scale)} 'Volume panel did not open')
        $system=(ConvertFrom-Json '{"en":"System sounds","es":"Sonidos del sistema","vi":"\u00c2m thanh h\u1ec7 th\u1ed1ng"}').$Language
        [void](Wait-For {[KometProbe]::ControlValue($Target,$system,$null) -match '^\d+$'} 'System sounds slider missing')
        $fixture=Start-Process -FilePath $probe -ArgumentList $eventName -WindowStyle Hidden -PassThru
        $name='Komet Mixer Probe'
        if (!$ready.WaitOne(3000)) {throw 'Silent audio fixture did not start'}
        Start-Sleep -Milliseconds 1100
        if ($name -in [KometProbe]::AccessibleNames($Target)) {throw 'Silent audio session appeared in the mixer'}
        [void]$advance.Set()
        if (!$ready.WaitOne(3000)) {throw 'Audio fixture did not start playback'}
        [void](Wait-For {$name -in [KometProbe]::AccessibleNames($Target)} 'Audio fixture did not appear in the open mixer')
        $verbs=(ConvertFrom-Json '{"en":["Mute","Unmute"],"es":["Silenciar","Reactivar sonido"],"vi":["T\u1eaft ti\u1ebfng","B\u1eadt ti\u1ebfng"]}').$Language
        $mute="$($verbs[0]) $name"
        $unmute="$($verbs[1]) $name"
        [void][KometProbe]::ControlValue($Target,$name,'61')
        [void](Wait-For {[KometProbe]::ControlValue($Target,$name,$null) -eq '61'} 'Mixer volume was not adjustable')
        if (![KometProbe]::InvokeControl($Target,$mute)) {throw 'Mixer mute button was unavailable'}
        [void](Wait-For {$unmute -in [KometProbe]::AccessibleNames($Target)} 'Mixer mute did not activate')
        Start-Sleep -Milliseconds 1100
        if ([KometProbe]::ControlValue($Target,$name,$null) -ne '61' -or $unmute -notin [KometProbe]::AccessibleNames($Target)) {
            throw 'Locally muted app disappeared before unmute'
        }
        if ($Capture) {Start-Sleep -Milliseconds 200; Snapshot $Target 'rust-mixer.png'}
        if (![KometProbe]::InvokeControl($Target,$unmute)) {throw 'Mixer unmute button was unavailable'}
        [void](Wait-For {$mute -in [KometProbe]::AccessibleNames($Target)} 'Mixer unmute did not activate')
        [void][KometProbe]::ControlValue($Target,$name,'0')
        Start-Sleep -Milliseconds 1100
        if ([KometProbe]::ControlValue($Target,$name,$null) -ne '0') {throw 'Locally silenced app disappeared at zero'}
        Click $Target $x $y
        [void](Wait-For {$r=Rect $Target; ($r.B-$r.T) -eq $bar} 'Volume panel did not close at zero')
        Click $Target $x $y
        [void](Wait-For {[KometProbe]::ControlValue($Target,$name,$null) -eq '0'} 'Zero volume app did not return after reopening')
        [void][KometProbe]::ControlValue($Target,$name,'61')
        [void](Wait-For {[KometProbe]::ControlValue($Target,$name,$null) -eq '61'} 'Could not restore volume from zero')
        [void]$advance.Set()
        if (!$ready.WaitOne(3000)) {throw 'Audio fixture did not switch to silence'}
        [void](Wait-For {$name -notin [KometProbe]::AccessibleNames($Target)} 'Silent player stayed in the mixer')
        [void]$advance.Set()
        if (!$ready.WaitOne(3000)) {throw 'Audio fixture did not resume'}
        [void](Wait-For {$name -in [KometProbe]::AccessibleNames($Target)} 'Resumed player did not return')
        if (![KometProbe]::InvokeControl($Target,$mute)) {throw 'Could not mute the resumed app'}
        [void](Wait-For {$unmute -in [KometProbe]::AccessibleNames($Target)} 'Resumed player did not mute')
        Click $Target $x $y
        [void](Wait-For {$r=Rect $Target; ($r.B-$r.T) -eq $bar} 'Volume panel did not close')
        Click $Target $x $y
        [void](Wait-For {$r=Rect $Target; ($r.B-$r.T) -gt ($bar+35*$scale)} 'Volume panel did not reopen')
        Start-Sleep -Milliseconds 1000
        if ($unmute -notin [KometProbe]::AccessibleNames($Target)) {throw 'Muted row missing after reopening'}
        if ($system -notin [KometProbe]::AccessibleNames($Target)) {throw 'System sounds missing after reopening'}
        if (![KometProbe]::InvokeControl($Target,$unmute)) {throw 'Cannot unmute after reopening'}
        [void](Wait-For {$mute -in [KometProbe]::AccessibleNames($Target)} 'Could not restore sound after reopening')
        [void]$release.Set()
        if (!$fixture.WaitForExit(3000)) {throw 'Audio fixture did not exit'}
        [void](Wait-For {$name -notin [KometProbe]::AccessibleNames($Target)} 'Closed audio app remained in the mixer')
        'PASS system sounds, silence, playback, resume, restoring zero and muted apps after reopening, and exit'
    } finally {
        [void]$release.Set()
        if ($fixture -and !$fixture.WaitForExit(3000)) {$fixture.Kill()}
        $advance.Dispose()
        $ready.Dispose()
        $release.Dispose()
    }
}
function Check-Backdrop($Target,[switch]$Collapsed) {
    $r=Rect $Target
    $w=$r.R-$r.L
    $h=$r.B-$r.T
    $screen=[Windows.Forms.Screen]::AllScreens | Where-Object {!$_.Primary} | Select-Object -First 1
    if (!$screen) {$screen=[Windows.Forms.Screen]::PrimaryScreen}
    $x=$screen.Bounds.Left + [int](($screen.Bounds.Width-$w)/2)
    $y=$screen.Bounds.Top + 120
    $fixture=New-Object KometPattern
    try {
        $fixture.FormBorderStyle='None'
        $fixture.StartPosition='Manual'
        $fixture.ShowInTaskbar=$false
        $fixture.TopMost=$true
        $fixture.Bounds=[Drawing.Rectangle]::new($x-12,$y-12,$w+24,$h+24)
        $fixture.Show()
        [Windows.Forms.Application]::DoEvents()
        [void][KometProbe]::DwmFlush()
        $corners=Sample-Corners $x $y $w $h
        [void][KometProbe]::SetWindowPos($Target,[IntPtr](-1),$x,$y,0,0,0x11)
        Start-Sleep -Milliseconds 300
        $name=if ($Capture) {
            if ($Collapsed) {'rust-backdrop-search.png'} else {'rust-backdrop-probe.png'}
        }
        $visibleCorners=Sample-Corners $x $y $w $h $name
        if (($corners -join ',') -ne ($visibleCorners -join ',')) {
            throw "The native backdrop changed desktop pixels outside the rounded panel ($corners -> $visibleCorners)"
        }
        "PASS desktop pixels outside the rounded glass panel ($w x $h)"
        if ($Collapsed) {return}
        $original=[KometProbe]::ControlValue($Target,$blurName,$null)
        $levels=0,1,10,25,50,75,100
        $measurements=foreach($level in $levels) {
            $value=$level.ToString()
            [void][KometProbe]::ControlValue($Target,$blurName,$value)
            [void](Wait-For {[KometProbe]::ControlValue($Target,$blurName,$null) -eq $value} "Backdrop blur did not reach $value%")
            Start-Sleep -Milliseconds 160
            Sample-Backdrop $Target
        }
        [void][KometProbe]::ControlValue($Target,$blurName,$original)
        $contrast=$measurements.Contrast
        $sharpness=$measurements | ForEach-Object {[Math]::Round($_.Sharpness, 2)}
        "Backdrop blur %: $($levels -join ', '), contrast: $($contrast -join ', '), edge sharpness: $($sharpness -join ', ')"
        if ($contrast[0] -lt 10 -or $contrast[-1] -ge ($contrast[0] * .75)) {
            throw 'Desktop contrast test did not demonstrate backdrop blur'
        }
        $range = $contrast[0] - $contrast[-1]
        if ([Math]::Abs($contrast[0] - $contrast[1]) -gt [Math]::Max(2.0, .09 * $range)) {
            throw 'The first backdrop blur step changed the desktop contrast abruptly'
        }
        if ($measurements[2].Sharpness -gt 0.8 * $measurements[0].Sharpness) {
            throw 'A low blur radius did not soften the stripe edges'
        }
        $mean=$measurements.Mean | Measure-Object -Minimum -Maximum
        if ($mean.Maximum - $mean.Minimum -gt 3) {throw 'Backdrop blur changed the mean tint'}
        for ($i=1; $i -lt $contrast.Count; $i++) {
            if ($contrast[$i] -gt $contrast[$i-1] + 2) {throw 'Backdrop contrast increased at a higher blur level'}
        }
        'PASS variable backdrop blur with fixed tint'
    } finally {
        [void][KometProbe]::SetWindowPos($Target,[IntPtr](-2),$r.L,$r.T,0,0,0x11)
        $fixture.Dispose()
    }
}
$env:KOMET_DATA=Join-Path $env:TEMP ("KometNative-"+[Guid]::NewGuid())
New-Item -ItemType Directory -Path $env:KOMET_DATA | Out-Null
$config=@('shortcut=Ctrl+Alt+F11','replaceStart=true')
if ($WinKeyOnly) { $config=@('shortcut=Win','replaceStart=false') }
if ($Language -ne 'en') {$config += "language=$Language"}
$profile=Join-Path $env:KOMET_DATA 'launcher.ini'
Set-Content -LiteralPath $profile -Value $config -Encoding utf8
$clock=[Diagnostics.Stopwatch]::StartNew()
$stderr=Join-Path $env:KOMET_DATA 'stderr.log'
$appearance=Join-Path $env:KOMET_DATA 'glass.json'
Set-Content -LiteralPath $appearance -Value (@{ ColorTheme=$ColorTheme } | ConvertTo-Json -Compress) -Encoding ascii
if ($BackdropOnly) {
    Set-Content -LiteralPath $appearance -Value (@{ ColorTheme=$ColorTheme; Material='Glass' } | ConvertTo-Json -Compress) -Encoding ascii
}
if ($DetailsOnly) {
    # Prime the isolated profile for hosts where Explorer's AppsFolder is unavailable.
    Set-Content -LiteralPath (Join-Path $env:KOMET_DATA 'applications.json') -Value '[{"Id":"Microsoft.WindowsNotepad_8wekyb3d8bbwe!App","Name":"Notepad"}]' -Encoding ascii
}
$startup=@{FilePath=(Resolve-Path $Exe);WindowStyle='Hidden';PassThru=$true;RedirectStandardError=$stderr}
$process=$null
$predecessor=$null
$release=$null
try {
    if ($Handoff) {
        Set-Content -LiteralPath $appearance -Value '{"Width":512}' -Encoding ascii
        Set-Content -LiteralPath $profile -Value 'shortcut=Ctrl+Alt+F11','replaceStart=true','language=es' -Encoding utf8
        $eventName='Local\KometHandoff-' + [Guid]::NewGuid()
        $release=[Threading.EventWaitHandle]::new($false,[Threading.EventResetMode]::ManualReset,$eventName)
        $hold="`$release=[Threading.EventWaitHandle]::OpenExisting('$eventName'); try {[void]`$release.WaitOne(8000)} finally {`$release.Dispose()}"
        $encoded=[Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($hold))
        $predecessor=Start-Process -FilePath (Get-Command powershell.exe).Source -WindowStyle Hidden -PassThru -ArgumentList '-NoProfile','-EncodedCommand',$encoded
        $startup.ArgumentList=@('--after', $predecessor.Id)
    }
    $process=Start-Process @startup
    if ($Handoff) {
        Start-Sleep -Milliseconds 600
        if ($process.HasExited -or $predecessor.HasExited) {throw 'The handoff did not wait on a live predecessor'}
        if ([KometProbe]::FindWindow('Komet.Native.Launcher','Komet') -ne [IntPtr]::Zero) {throw 'The launcher initialized before its predecessor exited'}
        Set-Content -LiteralPath $appearance -Value '{"Width":620}' -Encoding ascii
        Set-Content -LiteralPath $profile -Value $config -Encoding utf8
        [void]$release.Set()
        if (!$predecessor.WaitForExit(2000)) {throw 'The handoff predecessor did not exit'}
    }
    [void](Wait-For {
        $candidate=[IntPtr]::Zero
        while (($candidate=[KometProbe]::FindWindowEx([IntPtr]::Zero,$candidate,'Komet.Native.Launcher','Komet')) -ne [IntPtr]::Zero) {
            [uint32]$owner=0
            [void][KometProbe]::GetWindowThreadProcessId($candidate,[ref]$owner)
            if ($owner -eq $process.Id) {$script:Hwnd=$candidate;return $true}
        }
        return $false
    } 'Native window did not initialize')
    "Window created in $([Math]::Round($clock.Elapsed.TotalMilliseconds,1)) ms"
    $edit=[KometProbe]::FindWindowEx($Hwnd,[IntPtr]::Zero,'Edit',$null)
    if ($edit -eq [IntPtr]::Zero) {throw 'Native text input missing'}
    $fg=[KometProbe]::GetForegroundWindow()
    $bounds=Rect $fg
    $class=New-Object Text.StringBuilder 96
    [void][KometProbe]::GetClassName($fg,$class,96)
    "Foreground class $class style $([KometProbe]::GetWindowLong($fg,-16).ToString('x')) ($($bounds.L), $($bounds.T), $($bounds.R), $($bounds.B))"
    $activation=[Diagnostics.Stopwatch]::StartNew()
    if ($WinKeyOnly) {
        Start-Sleep -Milliseconds 500
        foreach ($key in 0x5b,0x5c) {
            foreach ($open in $true,$false) {
                [KometProbe]::TapWin($key)
                [void](Wait-For { [KometProbe]::IsWindowVisible($Hwnd) -eq $open } "Win $key did not set launcher visibility to $open")
                Start-Sleep -Milliseconds 400
                if ([KometProbe]::GetAsyncKeyState($key) -lt 0) {throw "Win $key stuck down"}
                if ([KometProbe]::IsWindowVisible($Hwnd) -ne $open) {throw "Win $key toggled twice"}
                $active=[KometProbe]::GetForegroundWindow()
                [uint32]$owner=0
                [void][KometProbe]::GetWindowThreadProcessId($active,[ref]$owner)
                if ((Get-Process -Id $owner -ErrorAction SilentlyContinue).ProcessName -eq 'StartMenuExperienceHost') {
                    throw "Win $key activated Windows Start"
                }
                if ($open -and ![KometProbe]::SearchFocused($Hwnd,$edit)) {throw "Win $key did not focus Komet search"}
            }
            "PASS Win $key opened, focused and closed Komet without leaving Win held"
        }
        return
    }
    if ($PostedHotkey) { [void][KometProbe]::PostMessage($Hwnd,0x312,[IntPtr]1,[IntPtr]::Zero) }
    else { [KometProbe]::Shortcut() }
    [void](Wait-For {[KometProbe]::IsWindowVisible($Hwnd)} 'Launcher did not open')
    [void][KometProbe]::DwmFlush()
    $foregroundOwned=[KometProbe]::GetForegroundWindow() -eq $Hwnd
    "Activation acquired foreground: $foregroundOwned"
    "First show + DwmFlush $([Math]::Round($activation.Elapsed.TotalMilliseconds,1)) ms"
    [void](Wait-For {
        $r=Rect $Hwnd
        ($r.B-$r.T) -eq [Math]::Round(62*[KometProbe]::GetDpiForWindow($Hwnd)/96)
    } 'Opening did not settle at the configured search height')
    if ($MixerOnly) {
        Check-Mixer $Hwnd
        return
    }
    if ($BackdropOnly) {
        $r=Rect $Hwnd
        $scale=[KometProbe]::GetDpiForWindow($Hwnd) / 96
        Click $Hwnd ([int](($r.R - $r.L) - 70*$scale)) ([int](31*$scale))
        [void](Wait-For {$blurName -in [KometProbe]::AccessibleNames($Hwnd)} 'Backdrop blur setting did not appear')
        Start-Sleep -Milliseconds 180
        Check-Backdrop $Hwnd
        return
    }
    if ($MeteorsOnly) {
        $labels = (ConvertFrom-Json '{"en":["Meteor speed","Meteor duration"],"es":["Velocidad de meteoros","Duraci\u00f3n de meteoros"],"vi":["T\u1ed1c \u0111\u1ed9 sao b\u0103ng","Th\u1eddi l\u01b0\u1ee3ng sao b\u0103ng"]}').$Language
        $r=Rect $Hwnd
        $scale=[KometProbe]::GetDpiForWindow($Hwnd) / 96
        $x=[int](($r.R - $r.L) - 70*$scale)
        $y=[int](31*$scale)
        Click $Hwnd $x $y
        [void](Wait-For {
            $names=[KometProbe]::AccessibleNames($Hwnd)
            $labels[0] -in $names -and $labels[1] -in $names
        } 'Meteor speed and duration settings did not appear')
        if ([KometProbe]::ControlValue($Hwnd,$labels[0],$null) -ne '100' -or [KometProbe]::ControlValue($Hwnd,$labels[1],$null) -ne '1300') {
            throw 'Meteor settings did not load the previous animation defaults'
        }
        Start-Sleep -Milliseconds 180
        $r=Rect $Hwnd
        $w=$r.R-$r.L
        $h=$r.B-$r.T
        if (![KometProbe]::Inside($Hwnd,[int]($w/2),($h-1)) -or ![KometProbe]::Inside($Hwnd,($w-1),[int]($h/2))) {
            throw 'The rounded region clipped the last row or column'
        }
        [void][KometProbe]::ControlValue($Hwnd,$labels[0],'160')
        [void][KometProbe]::ControlValue($Hwnd,$labels[1],'2400')
        [void](Wait-For {
            [KometProbe]::ControlValue($Hwnd,$labels[0],$null) -eq '160' -and
                [KometProbe]::ControlValue($Hwnd,$labels[1],$null) -eq '2400'
        } 'Meteor settings did not accept new speed and duration values')
        $beam=(ConvertFrom-Json '{"en":"Border meteors","es":"Meteoros del borde","vi":"Sao b\u0103ng tr\u00ean vi\u1ec1n"}').$Language
        if (![KometProbe]::InvokeControl($Hwnd,$beam)) {throw 'Meteor toggle missing'}
        [void](Wait-For {
            $names=[KometProbe]::AccessibleNames($Hwnd)
            $labels[0] -notin $names -and $labels[1] -notin $names
        } 'Disabled meteor settings remained visible')
        [void][KometProbe]::InvokeControl($Hwnd,$beam)
        [void](Wait-For {$labels[1] -in [KometProbe]::AccessibleNames($Hwnd)} 'Meteor settings did not return')
        if ($Capture) {Snapshot $Hwnd 'rust-meteor-settings.png'}
        Click $Hwnd $x $y
        [void](Wait-For {
            $stored = Get-Content -LiteralPath $appearance -Raw | ConvertFrom-Json
            $stored.MeteorSpeed -eq 160 -and $stored.MeteorDurationMs -eq 2400
        } 'Meteor settings did not persist')
        'PASS meteor speed and duration defaults, editing and persistence'
        return
    }
    $r=Rect $Hwnd
    if ([KometProbe]::Inside($Hwnd,0,0) -or ![KometProbe]::Inside($Hwnd,300,30)) {throw 'Rounded native region did not match the panel'}
    if ($r.B-$r.T -gt 110) {throw 'Collapsed window exceeds the search bar'}
    $searchHeight=$r.B-$r.T
    if ($Accessibility -or $ClockOnly) {
        [void](Wait-For {
            $now = Get-Date
            $format = 'HH:mm, dd/MM/yyyy'
            $culture = [Globalization.CultureInfo]::InvariantCulture
            $expected = $now.ToString($format, $culture)
            $previous = $now.AddMinutes(-1).ToString($format, $culture)
            $names = [KometProbe]::AccessibleNames($Hwnd)
            $expected -in $names -or $previous -in $names
        } 'The search bar did not show the current 24-hour time and date')
        if ($Capture) {Snapshot $Hwnd 'rust-clock.png'}
        Press $edit 9
        Press $edit 9
        [void](Wait-For {[KometProbe]::FocusName($Hwnd) -eq $text.Appearance} 'Appearance did not receive keyboard focus')
        Space $Hwnd $edit
        [void](Wait-For {[KometProbe]::FocusName($Hwnd) -eq $text.Mode} 'Appearance settings did not open')
        for ($i = 0; $i -lt 11; $i++) { Press $edit 9 }
        [void](Wait-For {[KometProbe]::FocusName($Hwnd) -eq $text.Clock} 'Clock setting is missing from keyboard navigation')
        Space $Hwnd $edit
        [void](Wait-For {
            -not ([KometProbe]::AccessibleNames($Hwnd) -match $clockPattern) -and
                $false -eq (Get-Content -LiteralPath $appearance -Raw | ConvertFrom-Json).ShowClock
        } 'Clock did not disappear or save its disabled preference')
        Space $Hwnd $edit
        [void](Wait-For {
            ([KometProbe]::AccessibleNames($Hwnd) -match $clockPattern) -and
                $true -eq (Get-Content -LiteralPath $appearance -Raw | ConvertFrom-Json).ShowClock
        } 'Clock did not reappear or save its enabled preference')
        Press $edit 27
        [void](Wait-For {$r=Rect $Hwnd;($r.B-$r.T) -eq $searchHeight} 'Settings did not collapse after the clock check')
        'PASS local clock format, keyboard toggle and persistence'
        if ($ClockOnly) {return}
    }
    if ($Handoff) {
        $loadedWidth=[Math]::Round(620*[KometProbe]::GetDpiForWindow($Hwnd)/96)
        [void](Wait-For {
            $r=Rect $Hwnd
            ($r.R-$r.L) -eq $loadedWidth -and $text.Search -in [KometProbe]::AccessibleNames($Hwnd)
        } 'Handoff did not load the settings saved by its predecessor')
        $duplicate=Start-Process -FilePath (Resolve-Path $Exe) -WindowStyle Hidden -PassThru
        if (!$duplicate.WaitForExit(2000) -or $duplicate.ExitCode -ne 0) {throw 'Duplicate launcher did not exit cleanly'}
        'PASS handoff loaded final profile and duplicate exited cleanly'
    }
    [int]$backdrop=0
    if ([KometProbe]::DwmGetWindowAttribute($Hwnd,38,[ref]$backdrop,4) -eq 0 -and $backdrop -ne 1) {
        throw "DWM injected a whole-window backdrop (type $backdrop)"
    }
    if ($Capture) {Snapshot $Hwnd 'rust-opening.png'}
    if ($DetailsOnly) {
        [void][KometProbe]::SendMessage($edit,0x0c,[IntPtr]::Zero,'notepad')
        [void](Wait-For {'Notepad' -in [KometProbe]::AccessibleNames($Hwnd)} 'No application result for the chevron check')
        Start-Sleep -Milliseconds 180
        $r=Rect $Hwnd
        $scale=[KometProbe]::GetDpiForWindow($Hwnd) / 96
        $x=[int](($r.R-$r.L) - 32*$scale)
        $y=[int](86.5*$scale)
        if ($Capture) {Snapshot $Hwnd 'rust-chevron-closed.png'}
        Click $Hwnd $x $y
        [void](Wait-For {$text.Location -in [KometProbe]::AccessibleNames($Hwnd)} 'The chevron did not open app details')
        if ($Capture) {Start-Sleep -Milliseconds 180; Snapshot $Hwnd 'rust-chevron-open.png'}
        Click $Hwnd $x $y
        [void](Wait-For {$text.Location -notin [KometProbe]::AccessibleNames($Hwnd)} 'The chevron did not close app details')
        Click $Hwnd $x $y
        [void](Wait-For {$text.Location -in [KometProbe]::AccessibleNames($Hwnd)} 'The chevron did not reopen app details during reversal')
        Press $edit 27
        [void](Wait-For {$text.Location -notin [KometProbe]::AccessibleNames($Hwnd)} 'Escape did not close app details after reversal')
        'PASS app details opening, closing and rapid reversal'
        return
    }
    Space $Hwnd $edit
    [void](Wait-For {[KometProbe]::SendMessage($edit,0x0e,[IntPtr]::Zero,[IntPtr]::Zero) -eq [IntPtr]1} 'Space did not type into the query')
    [void][KometProbe]::SendMessage($edit,0x0c,[IntPtr]::Zero,'notepad')
    [void](Wait-For {$r=Rect $Hwnd;($r.B-$r.T) -gt 96} 'Search did not show Shell results')
    Start-Sleep -Milliseconds 280
    if ($Capture) {
        Snapshot $Hwnd 'rust-results.png'
        [void][KometProbe]::SendMessage($edit,0xb1,[IntPtr]::Zero,[IntPtr](-1))
        [void][KometProbe]::PostMessage($edit,0x101,[IntPtr]0x11,[IntPtr]::Zero)
        Start-Sleep -Milliseconds 120
        Snapshot $Hwnd 'rust-selection.png'
    }
    if ($Accessibility) {
        [void](Wait-For {
            $names=[KometProbe]::AccessibleNames($Hwnd)
            ($text.Search -in $names) -and ('Notepad' -in $names)
        } 'Native accessibility provider did not expose search and results')
        "PASS accessibility names for search and result"
        [void][KometProbe]::PostMessage($edit,0x102,[IntPtr]1,[IntPtr]1)
        Press $edit 46
        [void](Wait-For {[KometProbe]::SendMessage($edit,0x0e,[IntPtr]::Zero,[IntPtr]::Zero) -eq [IntPtr]::Zero} 'Ctrl+A followed by Delete did not clear the query')
        [void][KometProbe]::SendMessage($edit,0x0c,[IntPtr]::Zero,'notepad')
        [void](Wait-For {$r=Rect $Hwnd;($r.B-$r.T) -gt 100} 'Search result did not expand for the details check')
        $r=Rect $Hwnd
        Click $Hwnd ($r.R-$r.L-32) 82
        [void](Wait-For {
            $names=[KometProbe]::AccessibleNames($Hwnd)
            ($text.Admin -in $names) -and ($text.Location -in $names)
        } 'Inline result details did not expose app commands')
        if ($Capture) {Start-Sleep -Milliseconds 180; Snapshot $Hwnd 'rust-details.png'}
        Press $edit 27
        [void](Wait-For {$text.Location -notin [KometProbe]::AccessibleNames($Hwnd)} 'Inline result details did not collapse')
        'PASS Ctrl+A/Delete and inline result details'
        [void][KometProbe]::SendMessage($edit,0x0c,[IntPtr]::Zero,'zz_komet_no_such_application_zz')
        [void](Wait-For {
            "$($text.Web) `"zz_komet_no_such_application_zz`"" -in [KometProbe]::AccessibleNames($Hwnd)
        } 'Unmatched application search did not expose the Google fallback')
        "PASS Google search fallback"
    }
    Press $edit 40
    Press $edit 38
    [void][KometProbe]::SendMessage($edit,0x0c,[IntPtr]::Zero,'')
    [void](Wait-For {$r=Rect $Hwnd;($r.B-$r.T) -eq $searchHeight} 'Clearing the query did not collapse the panel')
    $r=Rect $Hwnd
    $width=$r.R-$r.L
    $dpi=[KometProbe]::GetDpiForWindow($Hwnd)
    "Collapsed geometry: $width x $searchHeight at $dpi DPI"
    Press $edit 9
    [void](Wait-For {[KometProbe]::FocusName($Hwnd) -eq $text.Volume} 'Tab did not move from the query to Volume')
    Press $edit 9
    [void](Wait-For {[KometProbe]::FocusName($Hwnd) -eq $text.Appearance} 'Tab did not move from Volume to Appearance')
    Space $Hwnd $edit
    [void](Wait-For {$r=Rect $Hwnd;($r.B-$r.T) -gt 155} 'Appearance panel did not open')
    [void](Wait-For {
        [KometProbe]::FocusName($Hwnd) -eq $text.Mode -and $text.Radius -in [KometProbe]::AccessibleNames($Hwnd)
    } 'Localized appearance controls did not render with keyboard focus')
    $themeName=@{MaterialUI='Material UI'; Coder='Coder'; GayMode='Gay Mode'}[$ColorTheme]
    if ($themeName) {
        $themeLabel=(ConvertFrom-Json '{"en":"Color theme","es":"Tema de color","vi":"Ch\u1ee7 \u0111\u1ec1 m\u00e0u"}').$Language
        if ([KometProbe]::ControlValue($Hwnd,$themeLabel,$null) -ne $themeName) {throw "Expected $themeName in Appearance"}
    }
    Space $Hwnd $edit
    $prefs=Join-Path $env:KOMET_DATA 'glass.json'
    [void](Wait-For {(Test-Path -LiteralPath $prefs) -and ((Get-Content -LiteralPath $prefs -Raw | ConvertFrom-Json).Material -eq 'Glass')} 'Appearance selection did not persist')
    if ($themeName) {
        if ((Get-Content -LiteralPath $prefs -Raw | ConvertFrom-Json).ColorTheme -ne $ColorTheme) {throw "Glass reset $themeName"}
        "PASS $themeName in Standard and Glass"
    }
    if ([KometProbe]::SendMessage($edit,0x0e,[IntPtr]::Zero,[IntPtr]::Zero) -ne [IntPtr]::Zero) {throw 'Space activation changed the query'}
    'PASS keyboard appearance activation preserved the query'
    $work=[Windows.Forms.Screen]::FromHandle($Hwnd).WorkingArea
    $limit=$work.Bottom - (Rect $Hwnd).T - [Math]::Ceiling(10*$dpi/96)
    $settingsHeight=[Math]::Min($limit, $searchHeight+[Math]::Round(581*$dpi/96))
    [void](Wait-For {
        $r=Rect $Hwnd
        ($r.B-$r.T) -eq $settingsHeight -and ![KometProbe]::Inside($Hwnd,([int]($searchHeight / 6)),1)
    } 'The Glass settings panel did not settle at its full height and radius')
    if ($settingsHeight -lt $searchHeight+[Math]::Round(581*$dpi/96)) {
        [void][KometProbe]::PostMessage($edit,0x20a,[IntPtr](-2400 -shl 16),[IntPtr]::Zero)
        [void](Wait-For {$text.Admin -in [KometProbe]::AccessibleNames($Hwnd) -and $text.Mode -notin [KometProbe]::AccessibleNames($Hwnd)} 'Scrolling did not reach the final setting')
        [void][KometProbe]::PostMessage($edit,0x20a,[IntPtr](2400 -shl 16),[IntPtr]::Zero)
        [void](Wait-For {$text.Mode -in [KometProbe]::AccessibleNames($Hwnd)} 'Scrolling did not return to the first setting')
        'PASS settings overflow and wheel navigation'
    }
    Check-GlassRegion $Hwnd $searchHeight
    if ($Capture) {Snapshot $Hwnd 'rust-glass.png'}
    if ($BackdropProbe) {Check-Backdrop $Hwnd}
    Press $edit 27
    Start-Sleep -Milliseconds 230
    $r=Rect $Hwnd
    if ([Math]::Abs(($r.B-$r.T)-$searchHeight) -gt 1) {throw 'Glass panel did not collapse to search height'}
    Check-GlassRegion $Hwnd $searchHeight
    if ($Capture) {Snapshot $Hwnd 'rust-glass-search.png'}
    if ($BackdropProbe) {Check-Backdrop $Hwnd -Collapsed}
    'PASS Glass backdrop region matches collapsed and expanded panels'
    foreach ($query in @('notepad','','calc','zz_komet_no_such_application_zz','','notepad','')) {
        [void][KometProbe]::SendMessage($edit,0x0c,[IntPtr]::Zero,$query)
        Start-Sleep -Milliseconds 13
    }
    $collapseMs=Wait-For {$r=Rect $Hwnd;($r.B-$r.T) -eq $searchHeight} 'Interrupted search left a stale panel height'
    [void][KometProbe]::SendMessage($edit,0x0c,[IntPtr]::Zero,'notepad')
    [void](Wait-For {'Notepad' -in [KometProbe]::AccessibleNames($Hwnd)} 'Search did not recover after interrupted expansion')
    [void][KometProbe]::SendMessage($edit,0x0c,[IntPtr]::Zero,'')
    Start-Sleep -Milliseconds 230
    "PASS rapid query changes and repeated Glass expansion (collapse wait $([Math]::Round($collapseMs,1)) ms)"
    Click $Hwnd ($width-28) 30
    Start-Sleep -Milliseconds 260
    if ($Capture) {Snapshot $Hwnd 'rust-power.png'}
    Click $Hwnd ($width-112) 30
    [void](Wait-For {$r=Rect $Hwnd;($r.B-$r.T) -gt 98} 'Restart did not show a confirmation')
    [void](Wait-For {[KometProbe]::FocusName($Hwnd) -eq $text.Cancel -and $text.Restart -in [KometProbe]::AccessibleNames($Hwnd)} 'Localized power confirmation did not focus Cancel')
    Press $edit 27
    [void](Wait-For {$r=Rect $Hwnd;($r.B-$r.T) -lt 80} 'Escape did not cancel the confirmation')
    "PASS power confirmation and cancel"
    Click $Hwnd ($width-28) 30
    Start-Sleep -Milliseconds 250
    Click $Hwnd ($width-114) 30
    [void](Wait-For {$r=Rect $Hwnd;($r.B-$r.T) -gt 98} 'Volume panel did not expand')
    if ($Capture) {Snapshot $Hwnd 'rust-volume.png'}
    Press $edit 27
    Start-Sleep -Milliseconds 250
    Press $edit 27
    [void](Wait-For {!([KometProbe]::IsWindowVisible($Hwnd))} 'Escape did not hide Komet')
    if ($foregroundOwned) {
        "Escape restored previous foreground: $([KometProbe]::GetForegroundWindow() -eq $fg)"
    }
    $times=for($n=0;$n -lt 5;$n++){
        $ready=[Diagnostics.Stopwatch]::StartNew()
        [void][KometProbe]::PostMessage($Hwnd,0x312,[IntPtr]1,[IntPtr]::Zero)
        [void](Wait-For {[KometProbe]::IsWindowVisible($Hwnd)} 'Repeated activation failed')
        if ($ReducedMotion) {
            $r=Rect $Hwnd
            if (($r.R-$r.L) -ne $width -or ($r.B-$r.T) -ne $searchHeight) {
                throw 'Opening animated before reaching the reduced-motion size'
            }
        }
        [void][KometProbe]::DwmFlush()
        $ready.Elapsed.TotalMilliseconds
        [void][KometProbe]::PostMessage($Hwnd,0x312,[IntPtr]1,[IntPtr]::Zero)
        [void](Wait-For {!([KometProbe]::IsWindowVisible($Hwnd))} 'Repeated dismissal failed')
    }
    "Warm activation + DwmFlush samples (ms): $($times -join ', ')"
    if ($ReducedMotion) {'PASS immediate opening at the reduced-motion size'}
    if ($Motion) {
        [void][KometProbe]::PostMessage($Hwnd,0x312,[IntPtr]1,[IntPtr]::Zero)
        $openingRect=$null
        [void](Wait-For {
            $r=Rect $Hwnd
            if ([KometProbe]::IsWindowVisible($Hwnd) -and ($r.R-$r.L) -lt $width) {
                $script:openingRect=$r
                return $true
            }
            return $false
        } 'Warm launch did not show the opening scale')
        [void](Wait-For {$r=Rect $Hwnd;($r.R-$r.L) -eq $width} 'Opening scale did not settle at full width')
        $settled=Rect $Hwnd
        if ($openingRect.T -ne $settled.T -or [Math]::Abs(($openingRect.L+$openingRect.R)-($settled.L+$settled.R)) -gt 1) {
            throw 'Opening scale did not stay anchored to the top and horizontal center'
        }
        [void][KometProbe]::PostMessage($Hwnd,0x312,[IntPtr]1,[IntPtr]::Zero)
        $closingWidth=0
        [void](Wait-For {
            $r=Rect $Hwnd
            if ([KometProbe]::IsWindowVisible($Hwnd) -and ($r.R-$r.L) -lt $width) {
                $script:closingWidth=$r.R-$r.L
                [void][KometProbe]::PostMessage($Hwnd,0x312,[IntPtr]1,[IntPtr]::Zero)
                return $true
            }
            return $false
        } 'Dismissal did not show the closing scale')
        [void](Wait-For {
            if (![KometProbe]::IsWindowVisible($Hwnd)) {throw 'The launcher hid during animation reversal'}
            $r=Rect $Hwnd
            ($r.R-$r.L) -eq $width
        } 'Reversing dismissal did not restore full width')
        "PASS opening scale, closing scale and reversal ($($openingRect.R-$openingRect.L) -> $width -> $closingWidth -> $width pixels)"
        Press $edit 27
        [void](Wait-For {!([KometProbe]::IsWindowVisible($Hwnd))} 'Reopened launcher did not dismiss')
    }
    if ($LaunchApps) {
        foreach ($app in @(@{Query='Character Map';Process='charmap'},@{Query='Calculator';Process='CalculatorApp'})) {
            if (Get-Process -Name $app.Process -ErrorAction SilentlyContinue) {
                "SKIP $($app.Query): already running"
                continue
            }
            [void][KometProbe]::PostMessage($Hwnd,0x312,[IntPtr]1,[IntPtr]::Zero)
            [void](Wait-For {[KometProbe]::IsWindowVisible($Hwnd)} 'Could not open for app launch')
            [void][KometProbe]::SendMessage($edit,0x0c,[IntPtr]::Zero,$app.Query)
            [void](Wait-For {$app.Query -in [KometProbe]::AccessibleNames($Hwnd)} "No result for $($app.Query)")
            Press $edit 13
            [void](Wait-For {!([KometProbe]::IsWindowVisible($Hwnd))} 'Successful launch did not dismiss Komet')
            [void](Wait-For {[bool](Get-Process -Name $app.Process -ErrorAction SilentlyContinue)} "$($app.Query) process did not start")
            "PASS launched $($app.Query)"
            foreach($target in (Get-Process -Name $app.Process -ErrorAction SilentlyContinue)) {
                if ($target.MainWindowHandle -ne [IntPtr]::Zero) {[void]$target.CloseMainWindow()}
            }
        }
    }
    if ($Monitors) {
        $savedCursor=New-Object 'KometProbe+Point'
        [void][KometProbe]::GetCursorPos([ref]$savedCursor)
        try {
            foreach ($screen in [Windows.Forms.Screen]::AllScreens) {
                $b=$screen.Bounds
                if (![KometProbe]::SetCursorPos($b.Left+[int]($b.Width/2),$b.Top+[int]($b.Height/2))) {
                    throw "Could not move the pointer to $($screen.DeviceName)"
                }
                [void][KometProbe]::PostMessage($Hwnd,0x312,[IntPtr]1,[IntPtr]::Zero)
                [void](Wait-For {[KometProbe]::IsWindowVisible($Hwnd)} 'Launcher did not open on the requested monitor')
                $dpi=[KometProbe]::GetDpiForWindow($Hwnd)
                $width=[Math]::Round([Math]::Min(620*$dpi/96,$b.Width-16*$dpi/96))
                [void](Wait-For {$r=Rect $Hwnd;[Math]::Abs(($r.R-$r.L)-$width) -le 2} 'Launcher width did not settle on the requested monitor')
                $r=Rect $Hwnd
                if ($r.L -lt $b.Left -or $r.R -gt $b.Right -or
                    [Math]::Abs(($r.R+$r.L)-($b.Right+$b.Left)) -gt 2 -or
                    [Math]::Abs($r.T-($b.Top+[Math]::Round($b.Height*.30))) -gt 1 -or
                    [Math]::Abs(($r.R-$r.L)-$width) -gt 2) {
                    throw "Launcher geometry did not match $($screen.DeviceName) at $dpi DPI"
                }
                "PASS monitor $($screen.DeviceName) at $dpi DPI ($($r.L), $($r.T))"
                [void][KometProbe]::PostMessage($Hwnd,0x312,[IntPtr]1,[IntPtr]::Zero)
                [void](Wait-For {!([KometProbe]::IsWindowVisible($Hwnd))} 'Launcher did not dismiss after monitor check')
            }
        } finally {
            [void][KometProbe]::SetCursorPos($savedCursor.X,$savedCursor.Y)
        }
    }
    if ($OutsideClick) {
        $savedCursor=New-Object 'KometProbe+Point'
        [void][KometProbe]::GetCursorPos([ref]$savedCursor)
        $fixture=New-Object KometPattern
        $script:FixturePressed=$false
        try {
            $fixture.FormBorderStyle='None'
            $fixture.StartPosition='Manual'
            $fixture.ShowInTaskbar=$false
            $fixture.TopMost=$true
            $r=Rect $Hwnd
            $fixture.Bounds=[Drawing.Rectangle]::new($r.R+12,$r.T,48,48)
            $fixture.Add_MouseDown({ $script:FixturePressed=$true })
            $fixture.Show()
            [Windows.Forms.Application]::DoEvents()
            [KometProbe]::Shortcut()
            [void](Wait-For {[KometProbe]::IsWindowVisible($Hwnd)} 'Could not open for an outside click')
            [void][KometProbe]::DwmFlush()
            Start-Sleep -Milliseconds 150
            if (![KometProbe]::ClickFixture($fixture.Handle,$fixture.Left+24,$fixture.Top+24)) {
                throw 'Outside-click fixture was obscured and was not clicked'
            }
            [void](Wait-For {$script:FixturePressed} 'Outside mouse input did not reach its non-activating target')
            [void](Wait-For {!([KometProbe]::IsWindowVisible($Hwnd))} 'Outside mouse input did not dismiss Komet')
            'PASS click-through to a non-activating window'
        } finally {
            $fixture.Dispose()
            [void][KometProbe]::SetCursorPos($savedCursor.X,$savedCursor.Y)
        }
    }
    if ($Desktop) {
        $savedCursor=New-Object 'KometProbe+Point'
        [void][KometProbe]::GetCursorPos([ref]$savedCursor)
        $screen=[Windows.Forms.Screen]::PrimaryScreen.Bounds
        $x=$screen.Left+[int]($screen.Width/2)
        $y=$screen.Top+[int]($screen.Height/2)
        try {
            if (![KometProbe]::SetCursorPos($x,$y)) {throw 'Could not place pointer away from the shell edges'}
            Start-Sleep -Milliseconds 350
            $desktopBefore=(Desktop-State) -join "`n"
            $desktopBefore
            [KometProbe]::Shortcut()
            [void](Wait-For {[KometProbe]::IsWindowVisible($Hwnd)} 'Desktop activation did not show Komet')
            if ($desktopBefore -ne ((Desktop-State) -join "`n")) {throw 'Desktop shell or PixelPerch state changed during activation'}
            Press $edit 27
            [void](Wait-For {!([KometProbe]::IsWindowVisible($Hwnd))} 'Desktop dismissal did not hide Komet')
            if ($desktopBefore -ne ((Desktop-State) -join "`n")) {throw 'Desktop shell or PixelPerch state changed after dismissal'}
            'PASS desktop shell and PixelPerch geometry through Komet show/hide'

            $fullscreen=New-Object Windows.Forms.Form
            try {
                $fullscreen.FormBorderStyle='None'
                $fullscreen.StartPosition='Manual'
                $fullscreen.ShowInTaskbar=$false
                $fullscreen.TopMost=$true
                $fullscreen.Bounds=$screen
                $fullscreen.Show()
                [Windows.Forms.Application]::DoEvents()
                if (![KometProbe]::ClickFixture($fullscreen.Handle,$x,$y)) {throw 'Could not click the fullscreen fixture'}
                [void](Wait-For {[KometProbe]::GetForegroundWindow() -eq $fullscreen.Handle} 'Fullscreen fixture did not acquire foreground')
                $before=Rect $fullscreen.Handle
                [KometProbe]::Shortcut()
                [void](Wait-For {[KometProbe]::IsWindowVisible($Hwnd) -and ([KometProbe]::GetWindowLong($Hwnd,-20) -band 8) -ne 0} 'Launcher did not open over the fullscreen fixture')
                $after=Rect $fullscreen.Handle
                if (!$before.Equals($after) -or ([KometProbe]::GetWindowLong($Hwnd,-20) -band 8) -eq 0) {throw 'Fullscreen overlay geometry or Z order did not match'}
                Press $edit 27
                [void](Wait-For {!([KometProbe]::IsWindowVisible($Hwnd)) -and [KometProbe]::GetForegroundWindow() -eq $fullscreen.Handle} 'Dismissal did not return to the fullscreen fixture')
                'PASS borderless fullscreen overlay and return to the previous window'
            } finally {$fullscreen.Dispose()}
        } finally {[void][KometProbe]::SetCursorPos($savedCursor.X,$savedCursor.Y)}
    }
    Start-Sleep -Milliseconds 450
    if ([KometProbe]::IsWindowVisible($Hwnd)) {throw 'Launcher was visible at the start of the idle sample'}
    $process.Refresh()
    $cpu=$process.TotalProcessorTime
    Start-Sleep -Seconds 5
    if ([KometProbe]::IsWindowVisible($Hwnd)) {throw 'Launcher appeared during the idle sample'}
    $process.Refresh()
    "Idle working set/private (MiB): $([Math]::Round($process.WorkingSet64/1MB,2)) / $([Math]::Round($process.PrivateMemorySize64/1MB,2))"
    "Idle CPU (ms over 5 s): $(($process.TotalProcessorTime-$cpu).TotalMilliseconds)"
    if ($Gpu) {
        try {
            $sample=Get-Counter '\GPU Engine(*)\Utilization Percentage' -ErrorAction Stop
            $attributed=@($sample.CounterSamples | Where-Object InstanceName -like "pid_$($process.Id)_*")
            if ($attributed.Count) {
                "Idle GPU app engine total: $(($attributed | Measure-Object CookedValue -Sum).Sum)%"
            } else {
                'Idle GPU: no process-specific GPU engine samples'
            }
        } catch {
            "Idle GPU counter unavailable: $($_.Exception.Message)"
        }
    }
    if ($Desktop) {$beforeExit=(Desktop-State) -join "`n"}
    [void][KometProbe]::PostMessage($Hwnd,0x10,[IntPtr]::Zero,[IntPtr]::Zero)
    if (!$process.WaitForExit(5000)) {throw 'Native shutdown timed out'}
    $process.Refresh()
    if ($null -ne $process.ExitCode -and $process.ExitCode -ne 0) {throw "Native shutdown exit code $($process.ExitCode)"}
    if ($Desktop) {
        if ($beforeExit -ne ((Desktop-State) -join "`n")) {throw 'Desktop shell or PixelPerch state changed when Komet exited'}
        'PASS desktop shell and PixelPerch geometry through Komet exit'
    }
    "PASS startup, search, appearance switching and persistence, repeated show/hide, clean shutdown ($Language)"
} catch {
    Write-Output ($_.Exception.ToString())
    throw
} finally {
    if ($release) {
        [void]$release.Set()
        if ($predecessor) {[void]$predecessor.WaitForExit(2000)}
        $release.Dispose()
    }
    if ($process -and !$process.HasExited) {
        if ($script:Hwnd) {[void][KometProbe]::PostMessage($script:Hwnd,0x10,[IntPtr]::Zero,[IntPtr]::Zero)}
        if (!$process.WaitForExit(5000)) {$process.Kill()}
    }
    if (Test-Path -LiteralPath $stderr) { Get-Content -LiteralPath $stderr }
    Remove-Item Env:KOMET_DATA -ErrorAction SilentlyContinue
}
