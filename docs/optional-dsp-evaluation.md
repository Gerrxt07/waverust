# Optional DSP evaluation

The audio experiments used a two-second, 48 kHz mono sine at 440 Hz, with
FFmpeg as a local reference tool. WaveRust does not depend on FFmpeg. These
checks measure frequency, duration and levels on a controlled signal. They
do not establish sound quality on speech, drums or dense mixes.

| Option | Result | Decision |
| --- | --- | --- |
| Time stretch | A rate of 0.8 produced 2.495 s at 440 Hz. | Evaluate an offline render path first. A stretch changes clip duration, fades and source-to-timeline mapping. |
| Pitch shift | Resampling and compensating tempo produced 1.995 s at 550 Hz. | Keep project duration fixed and compensate processor latency. Compare polyphonic and transient material before enabling a processor. |
| Equalizer | A +6 dB peaking filter at 440 Hz measured +6.00 dB. | Biquads fit a small EQ. Keep filter state per voice and initialize it when seeking. [W3C Audio EQ Cookbook](https://www.w3.org/TR/audio-eq-cookbook/) |
| Compressor | The test reduced steady-state RMS by 7.49 dB with a threshold of 0.2 and a 4:1 ratio. | Start with a stereo-linked detector and attack/release state. Preview and export need matching state at clip and seek boundaries. [Web Audio DynamicsCompressor](https://www.w3.org/TR/webaudio/#DynamicsCompressorNode) |
| LUFS normalization | Reference normalization measured −15.75 LUFS input and −23.05 LUFS output with a −19.29 dBTP output peak. | Use an offline analysis pass followed by gain. Constrain the target with true peak and keep peak normalization available as a separate effect. [ITU-R BS.1770-5](https://www.itu.int/rec/R-REC-BS.1770-5-202311-I/en) · [EBU R 128](https://tech.ebu.ch/publications/r128/) |
| GPU waveform rendering | The timeline already caches visible stereo meshes and draws through the OpenGL renderer. Peaks and geometry are prepared on the CPU. | Keep this path. Measure CPU preparation and GPU upload separately if real projects show frame drops. |

Signalsmith Stretch and Rubber Band are candidates for the time/pitch work.
Signalsmith requires integrating native C++ and compensating its input and
output latency. Rubber Band also needs a dependency and distribution decision
under its GPL or commercial licensing. Neither was added in this evaluation.
[Signalsmith Stretch](https://signalsmith-audio.com/code/stretch/) ·
[Rubber Band technical notes](https://breakfastquay.com/rubberband/technical.html) ·
[Rubber Band license](https://breakfastquay.com/rubberband/license.html)

The source spectrogram is available under **Analyze → Source spectrogram**.
It uses the existing RustFFT engine in a cancellable background job. Select
a clip or a time range within a clip. The view displays time, frequency and
relative-to-full-scale magnitude and leaves the project unmodified.
