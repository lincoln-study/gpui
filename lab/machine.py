"""What the machine is and which display adapter Direct3D gets."""
import os, platform, subprocess, time
from common import *

print(platform.platform(), platform.machine(), platform.processor(), os.cpu_count(), flush=True)
def ps(text, limit=120):
    try:
        done = subprocess.run(["powershell", "-NoProfile", "-Command", text], capture_output=True, text=True, timeout=limit)
        print(done.stdout.strip(), done.stderr.strip()[-500:], flush=True)
    except subprocess.TimeoutExpired:
        print("timeout", text[:80], flush=True)
ps("Get-CimInstance Win32_VideoController | Format-List Name,DriverVersion,AdapterRAM,CurrentHorizontalResolution,CurrentVerticalResolution,CurrentRefreshRate,VideoProcessor,PNPDeviceID")
ps("Get-CimInstance Win32_Processor | Format-List Name,NumberOfCores,NumberOfLogicalProcessors,MaxClockSpeed")
ps("Get-CimInstance Win32_ComputerSystem | Format-List Manufacturer,Model,TotalPhysicalMemory")
ps("Get-CimInstance Win32_OperatingSystem | Format-List Caption,Version,BuildNumber,FreePhysicalMemory")
ps("(Get-Item C:\\Windows\\System32\\d3d10warp.dll).VersionInfo | Format-List FileVersion,FileName; (Get-Item C:\\Windows\\System32\\d3d11.dll).VersionInfo | Format-List FileVersion")
ps("Get-Process | Where-Object {$_.ProcessName -match 'dwm|explorer|MsMpEng|csrss'} | Format-Table ProcessName,Id,SessionId,CPU,WorkingSet64; [System.Diagnostics.Process]::GetCurrentProcess().SessionId")
ps("Get-MpComputerStatus | Format-List RealTimeProtectionEnabled,AntivirusEnabled,AMServiceEnabled")
ps("Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.Screen]::AllScreens | Format-List DeviceName,Bounds,BitsPerPixel")
name = variants()[0]
app = start(name, "demo/welcome.loom", stdout=subprocess.PIPE, stderr=subprocess.STDOUT, env={**os.environ, "LOOM_HOST_TRACE": "1", "RUST_LOG": "info"})
time.sleep(8)
print("exited early" if app.poll() is not None else "window runs", flush=True)
shot = str(RESULT / "window.png").replace("'", "''")
ps(f"Add-Type -AssemblyName System.Windows.Forms, System.Drawing; $a=[System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $i=[System.Drawing.Bitmap]::new($a.Width,$a.Height); [System.Drawing.Graphics]::FromImage($i).CopyFromScreen($a.Location,[System.Drawing.Point]::Empty,$a.Size); $i.Save('{shot}')")
app.kill()
print(app.communicate()[0].decode("utf-8", "replace")[-3000:], flush=True)
