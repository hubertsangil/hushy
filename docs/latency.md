# Added latency (NFR-01: 40 ms or less)

**Not met: 126.7 ms** from the microphone to CABLE Output, noise cancellation on.
Measured 2026-12-17 on the Windows laptop, USB Condenser Microphone, VB-CABLE at
48 kHz, with `engine/examples/latency.rs`. One run.

## Where the time goes

| Part | About | Can Hushy change it? |
| --- | --- | --- |
| VB-CABLE, from writing to CABLE Input until CABLE Output records it | 87 to 100 ms | No |
| Capture period (WASAPI shared mode) | 10 ms | No |
| Hushy's buffer: one playback block and the 10 ms cushion | 20 ms | Partly, at the risk of dropouts |
| RNNoise, one frame late | 10 ms | No |

The parts overlap a little (the cable figure includes the output stream's own
buffer), so they do not add up exactly.

The cable figure was measured with tone bursts and no Hushy running. VB-CABLE's
"Max Latency" is 7168 samples here
(`HKLM\SOFTWARE\VB-Audio\Cable`, `VBAudioCableWDM_Latency`).

## Why 40 ms is out of reach in code

The cable alone takes more than twice the budget. Without it, capture, buffer and
RNNoise already use about 40 ms.

## What could lower it

- Lower "Max Latency" in `VBCABLE_ControlPanel.exe` (run as administrator, then
  restart Windows). Untested. It would shorten the largest part, but 40 ms end to
  end is still unlikely.
- Or change NFR-01 to cover Hushy's own delay and not the virtual cable's.

## Also found

- Audio that arrived before playback started stayed queued as delay, up to
  about 50 ms, and drained slowly. Fixed in `engine/src/pipe.rs`. The 126.7 ms
  run was before this fix and it has not been measured again.
- The latency Hushy reports (`Meters::latency_ms`) read 40.0 ms in the same run
  that measured 126.7 ms. It leaves out the output stream and the cable.
