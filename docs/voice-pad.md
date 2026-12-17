# Voice pad

The default way to shape the voice: one square on a pad. It replaces the five-band curve as the first thing the user sees. The curve stays, as **Fine tune**.

## Where it comes from

The idea is the Color Panel of Voicemeeter's IntelliPan. Checked on 2026-12-17:

| Voicemeeter | Source |
| --- | --- |
| Changes voice color with a 3-band equalizer; the top half adds a little reverb | VB-Audio user manual, [2020 Standard copy](https://www.oldergeeks.com/downloads/files/Voicemeeter_UserManual.pdf) |
| X runs -0.5 to +0.5, Y runs 0 to 1 | [Remote API](https://download.vb-audio.com/Download_CABLE/VoicemeeterRemoteAPI.pdf) (column realigned after text extraction) |
| Right-click changes the panel mode; double-click resets | Manual; [forum](https://forum.vb-audio.com/viewtopic.php?t=700) (search excerpt) |
| A square left off neutral colored the sound unnoticed | [Forum report](https://forum.vb-audio.com/viewtopic.php?t=1564) (search excerpt) |

Not found: the band frequencies and the reverb settings. The current Banana and Potato manuals were not read. The numbers below are Hushy's own.

## What Hushy does differently

| Problem there | Hushy |
| --- | --- |
| Neutral is not marked | A ring marks Neutral, at the bottom center |
| Axis labels are unclear (Lo, Hi, fx echo) | Warm, Bright, More room |
| No values | A sentence, and two values that take typed numbers |
| Reset is a hidden gesture | A Reset button, and double-click |
| No quick comparison | Hold to compare plays the voice without the pad and the bands |
| Other modes hide behind a right-click | One job; Pad and Fine tune are both visible |
| The effect is invisible | A small curve shows the tone change |

Four spots (Natural, Warm, Clear, Studio) place the square in one click.

## Values

Tone is -100 (warm) to +100 (bright). Room is 0 to 100%. Both start at 0.

| Spot | Tone | Room |
| --- | --- | --- |
| Natural | 0 | 0% |
| Warm | -50 | 0% |
| Clear | +50 | 0% |
| Studio | -25 | 35% |

Tone is its own three filters, in series with the five bands, so the pad never overwrites them. Gains scale linearly from 0 at Natural. The Fine tune curve includes the tone, so it shows what the microphone gets, and every band point sits on it.

| Filter | Tone -100 | Tone +100 |
| --- | --- | --- |
| Low shelf 300 Hz | +6 dB | -9 dB |
| Peak 3 kHz, Q 0.7 | -6 dB | +8 dB |
| High shelf 5 kHz | -10 dB | +10 dB |

Room is a short reverb after the compressor and before the limiter, so the gate and compressor do not act on its tail. From 0 to 100%: wet level up to 25%, decay 0.2 to 0.8 s. At 0% it is off. It adds no delay to the direct sound.

These numbers are starting points. Tune them by ear. The first set (±3 to 5 dB, shelves at 200 Hz and 8 kHz) could hardly be heard on speech.

A loud voice with high gain can clip at full warm or bright. Turn on the limiter to keep it under the ceiling.

## Behavior

| Input | Result |
| --- | --- |
| Click or drag on the pad | Moves the square; Shift moves a fifth as far |
| Arrow keys | 5 steps; 1 with Shift |
| Page Up, Page Down | Room 25 steps |
| Home, End | Tone 50 steps warmer, brighter |
| Double-click, Delete | Back to Neutral |
| Hold to compare (pointer or Space) | Pad and bands off while held |
| Reset | Tone and Room to 0; the bands keep their values |
| Toggle in the panel header | Turns tone, room and bands off, keeping their values |

The sentence: tone under 10 either way says nothing; 10 to 49 "A little brighter" or "A little warmer"; 50 and up "Brighter" or "Warmer". Room 1 to 49% adds "a little room", 50% and up "a big room". Both neutral reads "Natural".

The square's position is read by assistive technology as the two values, not as coordinates.
