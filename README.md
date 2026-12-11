<p align="center"><img src="crates/app/assets/brand/arke.svg" width="96" alt="SwiftFolder"></p>

# SwiftFolder

Файловый менеджер для Windows 10 и 11 на Rust. SwiftFolder основан на [Arke](https://github.com/Koimsurai/Arke) и распространяется по [AGPL-3.0](LICENSE).

[Скачать установщик для Windows x64](https://github.com/sbvxcdeqw1/SwiftFolder/releases/latest/download/SwiftFolder-setup.exe) · [Все релизы](https://github.com/sbvxcdeqw1/SwiftFolder/releases)

- Установщик создаёт ярлыки в меню «Пуск» и на рабочем столе.
- Вкладки по умолчанию скрыты. Папки можно открывать отдельными окнами.
- Размеры папок считаются в фоне. Пока SwiftFolder работает, он запоминает размеры недавно открытых папок и обновляет их при изменении файлов.
- Телефоны можно скрыть в разделе «Боковая панель и главная страница».
- Переключатель «Основной проводник Windows» находится вверху раздела «Общие». Он включает открытие папок из других приложений и Win+E. Там же можно включить автозапуск с открытием окна.
- В разделе «О программе и обновления» можно включить автообновление из релизов SwiftFolder. Перед установкой приложение проверяет подпись файла.

## Сборка

Соберите SwiftFolder на Windows c Rust и инструментами MSVC.

    cargo build --release --locked -p arke-app --bin arke

Установщик собирается через Inno Setup 6.7.4. Передайте полный путь к собранному exe.

    ISCC /DSourceExe=C:\path\to\target\release\arke.exe installer\swiftfolder.iss

Документация исходного проекта доступна в [репозитории Arke](https://github.com/Koimsurai/Arke).

## Выпуск обновлений

Для тега `swiftfolder-v<версия>` опубликуйте `swiftfolder-<версия>-setup.exe`,
`swiftfolder-<версия>.exe` и `swiftfolder-<версия>-notes.md`. У каждого файла должна
быть подпись `.minisig`. Добавьте контрольные суммы установщика и exe в файлы
`.sha256` для загрузки через резервную ленту релизов.

Команда `cargo xtask sign-update <версия> <файлы...>` подписывает файлы рядом с
оригиналами. Она читает зашифрованный ключ через `SWIFTFOLDER_SIGNING_KEY_FILE`
и пароль через `SWIFTFOLDER_KEY_PASSWORD`. Храните закрытый ключ и пароль вне
репозитория.
