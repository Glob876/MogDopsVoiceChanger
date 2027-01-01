# MogDop's Voice Changer

<p align="center">
  <img src="assets/logo.webp" width="128" alt="MogDop's Voice Changer Logo" />
</p>

Минималистичная программа для изменения голоса и обработки аудиофайлов на **Rust + egui**.

## Возможности
- **Обработка голоса в реальном времени (Linux, PipeWire / PulseAudio)**: автоматическое создание и удаление виртуального микрофона `MogDop's Voice Changer Mic`, мониторинг (`Слышать себя`), индикаторы уровня входа/выхода и состояния шумодава.
- **10 встроенных пресетов + свои**: `Чистый`, `Низкий / Бас`, `Демон`, `Бурундук`, `Робот`, `Рация`, `Мегафон`, `Телефон`, `Пещера`, `Киборг` с выровненной громкостью и сохранением пользовательских пресетов в JSON.
- **DSP-цепочка без блокировок**: усиление входа/выхода, шумодав (noise gate), сдвиг тона (pitch shift), кольцевой модулятор (робот), полосовой фильтр + перегруз, 3-полосный эквалайзер, хорус, эхо (дилей), реверберация и мягкий лимитер.
- **Обработка любых аудиофайлов через `ffmpeg`**: потоковое декодирование и кодирование (`wav`, `mp3`, `ogg`, `flac`, `m4a`, `opus`, `mp4` и др.) с предпрослушиванием (`ffplay`) и открытием папки.
- **Интерфейс**: переключение языка **RU / EN**, тёмная тема с зелёным акцентом, иконка в системном трее (`Показать окно`, `Обход`, `Выкл звук`, `Выход`).

> **Важно про платформы**: живой виртуальный микрофон сейчас реализован для **Linux (PipeWire / PulseAudio)**. В сборке для **Windows** (включая установщик со встроенными `ffmpeg.exe` и `ffplay.exe`) полностью работают интерфейс, пресеты, трей и обработка любых аудиофайлов; поддержка живого виртуального микрофона Windows WASAPI/VB-Cable запланирована на следующую версию. На **macOS (Apple Silicon)** доступны интерфейс, пресеты, трей, нативные диалоги выбора/сохранения файлов и обработка аудио через системный `ffmpeg`.

## Сборка из исходников
```bash
git clone https://github.com/Glob876/MogDopsVoiceChanger.git
cd MogDopsVoiceChanger
cargo build --release --jobs 2
./target/release/mogdops-voice-changer
```

### Зависимости для сборки на Linux
- `libpulse-dev` / `libpulse` (`pulse-simple`)
- `libgtk-3-dev`
- `libayatana-appindicator3-dev`
- `ffmpeg` и `zenity` (для обработки файлов и системных диалогов)

### macOS
- Готовые установщики `.dmg` со встроенными `ffmpeg` и `ffplay`:
  - **Apple Silicon (M1+)**: `MogDopsVoiceChanger-<версия>-macos-arm64.dmg`
  - **Intel**: `MogDopsVoiceChanger-<версия>-macos-x86_64.dmg`
- Установка: открыть `.dmg` и перетащить `MogDop's Voice Changer.app` в `Applications`.
- При первом запуске (если macOS скажет, что приложение от неизвестного разработчика) выполните в Терминале:
  ```bash
  xattr -cr "/Applications/MogDop's Voice Changer.app"
  ```
- Для сборки из исходников: Xcode Command Line Tools и `ffmpeg` (`brew install ffmpeg`).

## Лицензия
MIT — см. [LICENSE](LICENSE).
