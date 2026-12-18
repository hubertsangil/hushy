# Test fixtures

`voice.wav` is 1.5 s of an invented, speech-like voice (48 kHz, mono, 16-bit, the six
syllables of "Hello, can you hear me"). The tests use it as a stand-in for a person talking.

It is made by `scripts/make-test-voice.py` from a pulse train and vowel resonators. It is not a
recording of a person and not the output of any speech software, so it is this project's own work
under the project's MIT license. Run the script again to rebuild it; the result is the same each time.
