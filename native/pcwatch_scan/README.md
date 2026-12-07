# pcwatch_scan

Быстрый read-only обмер каталога для PCWatch — замена `PCWatch.Core.FileOps.Measure`.

## Зачем

Текущий `FileOps.Measure` создаёт `FileInfo` на каждый файл. На путях длиннее `MAX_PATH`
(260 символов) это бросает исключение, внешний `catch { }` обрывает обход — сканер теряет
поддеревья. На Gradle-кэше найдено 11 607 файлов из 52 301 вместо всех.

Замеры на одной машине (8 ядер, прогретый кэш):

| Каталог | `FileOps.Measure` | этот крейт |
|---|---|---|
| `C:\OS\Ai_Agent` — 20 537 файлов | 2,97–3,36 с | 0,036–0,043 с |
| `C:\OS\OrsofeyDownloader\.gradle` — 52 301 файл | 7,9–11,1 с, найдено 22% | 2,8–3,0 с, найдено 100% |

## Сборка

```powershell
cargo build --release
```

Результат: `target\release\pcwatch_scan.dll`.

Однопоточный режим для сравнения: `$env:RAYON_NUM_THREADS = 1`.

## API

```c
int32_t scan_measure(
    const uint8_t* path,   // UTF-8, без NUL на конце
    size_t         len,    // длина в байтах
    int64_t        min_age_ticks, // TimeSpan ticks; 0 = без фильтра
    uint64_t*      out_bytes,
    uint64_t*      out_files,
    int32_t (*cancel_callback)(void)); // NULL или thread-safe callback

uint32_t scan_abi_version(void); // 1
```

Коды возврата: `0` — успех, `-1` — плохие аргументы, `-2` — путь не найден или не файл/каталог,
`-3` — отмена через `cancel_callback`, `-4` — ошибка блокировки повторного сканирования.

Поведение совпадает с `FileOps.Measure`: симлинки и reparse point (junction) пропускаются,
ошибки доступа к отдельным записям игнорируются.

## Интеграция в C#

Интеграция находится в `src/PCWatch.Core/FileOps.cs`: она сохраняет `SafeFs.TrustedPath`,
передаёт `CancellationToken` callback-ом в native scanner и возвращается к управляемому обходу
при отсутствии DLL или неподходящей архитектуре. PCWatch целенаправленно собирается x64 под эту DLL.

DLL автоматически собирается `build.ps1`, копируется рядом с exe и входит в portable ZIP.

`ScanBench` из аудита показал на этой машине: полный скан очистки 5,07 → 3,42 с,
найдено файлов 2 387 → 2 572.
