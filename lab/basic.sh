#!/usr/bin/env bash
# Repeats the probe and a scene with the display driver disabled, as on a machine that has only the basic one.
set -uo pipefail
powershell -NoProfile -Command 'Get-PnpDevice -Class Display | Format-Table Status,FriendlyName,InstanceId -AutoSize; Get-PnpDevice -Class Display | Where-Object {$_.FriendlyName -match "Hyper-V"} | Disable-PnpDevice -Confirm:$false; Start-Sleep 5; Get-PnpDevice -Class Display | Format-Table Status,FriendlyName,InstanceId -AutoSize; Get-CimInstance Win32_VideoController | Format-List Name,CurrentHorizontalResolution,CurrentVerticalResolution'
python -X utf8 lab/probe.py
python -X utf8 lab/facts.py lab/plan-basic.txt
