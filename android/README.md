# Omatunes for Android

The phone-first companion to [Omatunes](../../README.md), sharing its name, its palette and
its audio engine — not its UI code. Kotlin, Jetpack Compose, Media3.

Licensed GPLv3-or-later (see `LICENSE` and `NOTICE`). The desktop Rust application in the
repository root is a separate MIT work.

## What exists today

- **Library** — reads the device audio index (MediaStore) and any folders you grant through
  the system picker, merging them by path with MediaStore winning. *New Songs* sorts by when
  a file arrived, not by query order. A folder grant is enough on its own, so the app stays
  usable when the broad audio permission is denied. Every page is also a horizontal swipe,
  and each page keeps its own scroll position.
- **Navigation** — the strip above the library is yours: Settings → Interface → Navigation
  shows, hides and reorders the pages, and changes land immediately. Now Playing is not a
  destination (it is the dock) and the equaliser lives inside the player, so the strip stays
  short. Hiding every page is refused.
- **Excluded folders** — Settings → Library skips folders, recursively, by SAF document id.
  Exclusion filters the scan; it never deletes anything, and the files stay where they are.
- **Playback** — a single `MediaSessionService` + ExoPlayer. Notification, lock screen,
  Bluetooth/headset controls, queue sheet, shuffle and repeat come from Media3.
- **Player** — a floating dock above every page, holding art, title, artist, like and
  play/pause with a hairline progress line. Tap or swipe up to expand it into the Now
  Playing screen, swipe down to put it back, and swipe left for the next song and right for
  the previous one. Swiping never stops playback, and the playhead updates on its own flow
  so the library under it does not recompose four times a second.
- **Webby** — anonymous YouTube Music search through NewPipe Extractor: public results only,
  no account, no cookies. Tap a result to stream it; the download mark writes a tagged M4A
  into `Music/Webby` (or a `Webby` subfolder of the first granted folder in SAF-only mode)
  and refreshes the library. YouTube sign-in and bot checks are reported, never worked around.
- **Equalizer** — our own DSP, in two modes over one shared state. *Graphic* is the sixteen
  bands of the reference screen (25 Hz → 16 kHz) with illuminated faders; *Parametric* is up
  to eight bands, each with its own frequency, gain, Q, filter shape (peak / low shelf / high
  shelf) and channel. Both feed the same engine: RBJ biquads, ±12 dB, optional bass/treble
  shelves, preamp with auto-preamp, balance, stereo width, soft-knee limiter, 20 ms parameter
  ramps, a 5 ms dry/wet crossfade when entering or leaving bypass or swapping topology, and
  bit-exact bypass. It runs as a Media3 `AudioProcessor`; no system or OEM equaliser is
  touched.
- **Presets** — the shared `eq_presets.json` shape. The file always carries the desktop's
  ten-band `bands_db` projection plus the phone's full `graphic_bands` (16) and optional
  `parametric` array, so a curve written on one platform loads on the other and a ten-band
  reader can safely ignore what it does not understand. Twenty approximate headphone/earbud
  curves live in-app.

Not built yet: portable `db.json` import/export, tag editing, widgets, backup/restore and a
signed release. Settings rows for those say "Soon" rather than pretending.

## Building

Requirements: JDK 17, Android SDK with platform 37.1 and build-tools 36.0.0, plus the
Gradle wrapper (checked in).

```bash
cd android
export JAVA_HOME=/usr/lib/jvm/java-17-openjdk
./gradlew :app:assembleDebug        # debug APK
./gradlew :app:testDebugUnitTest    # JVM tests, including the DSP conformance suite
```

`local.properties` must point at your SDK (`sdk.dir=/path/to/Android/Sdk`). It is ignored by
git.

The APK lands in `app/build/outputs/apk/debug/app-debug.apk`:

```bash
adb install -r app/build/outputs/apk/debug/app-debug.apk
```

## Design rules

- Anonymous, public sources only. No sign-in, no cookies, no credential storage.
- Phone-first layout, but the visual language is the desktop one: charcoal `#242326`,
  raised `#2C292B`, warm gold `#D7B46C`, text `#EAE5DF`. No gradients, no template cards.
- One player. The UI talks to the media session; it never owns an ExoPlayer.
- The equalizer is ours. Android's `Equalizer` effect and vendor "audio enhancements" are
  deliberately not used, so behaviour matches the desktop build.

## Module layout

```
app/src/main/java/io/github/habdelrahman510/omatunes/
  audio/       EqSettings, EqProcessorCore, Biquad, EqResponse, EqAudioProcessor,
               EqPresetFormat, EqRepository, HeadphonePresets
  data/        Track, LibraryRepository, LibraryScan, MediaStoreScanner, SafTreeScanner,
               LibrarySection, ExcludedFolder, NavigationPreferences,
               WebbyDownloader, M4aRemuxer, M4aTagger, StatsRepository
  online/      NewPipeDownloader, WebbyService
  playback/    PlaybackService, EqRenderersFactory, PlayerViewModel, MediaItems
  ui/          theme, components, library, player, settings, webby
```

The player lives in `ui/player`: `PlayerDock` is the collapsed bar drawn over every page,
`NowPlayingScreen` is the same player expanded, and `PlayerSwipes` is the shared gesture
recogniser (left = next, right = previous, up = expand, down = collapse) that yields to any
control the finger actually lands on.

`EqProcessorCore` and `EqSettings` contain no Android types, which is why the DSP tests run
on the JVM in milliseconds.
