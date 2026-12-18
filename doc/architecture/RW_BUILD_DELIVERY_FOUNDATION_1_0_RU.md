# RW_BUILD & DELIVERY FOUNDATION 1.0

Статус: действующий архитектурный контракт 1.0. Реализация и приёмка отслеживаются отдельно. Область: RW_KERNEL_MAX / RW_PILOT, Windows x64, native Wry/Tauri + D3D12. Не меняет математическое ядро, авторитет сцены, resource contracts, renderer, пользовательские данные или UX материальной системы. Базовые источники: `doc/current/QUALIFICATION.md`, `doc/current/BUILD.md`, canonical MASTER PLAN, действующий `PREPARE_FOR_RW_PILOT.bat`, `prepare_windows_release.bat`, Cargo workspace, vendor build scripts и Pilot verification entry. RC319 workflow подтверждён пользователем; это не полный native qualification.

## 1. Цель и границы

Разделить разработку, проверяемую сборку, доставку и запуск. При неизменных входах сборочные компоненты должны переиспользоваться. Художник получает готовый Windows Runtime через Pilot, а не компилирует Rust/C++/HLSL. Developer FULL SOURCE остаётся полноценной поставкой для воспроизводимой сборки и QA. Документация и история не участвуют в renderer/runtime, кроме реально используемых fixtures. Система сборки не становится вторым ресурсным хранилищем Workspace.


## 2. Нормативные принципы

| ID | Требование |
|---|---|
| BD-01 | Один source tree, canonical SOURCE_IDENTITY и pinned Cargo.lock. Source build не обновляет их сам. |
| BD-02 | Developer source и artist runtime — независимые типы поставок. Не требовать toolchain для artist runtime. |
| BD-03 | Build identity, component input identity, output identity и qualification receipt — разные сущности. |
| BD-04 | Cache hit разрешается только на проверяемом совпадении полного входного контекста и требуемых выходов. Timestamps/имя RC не доказательство. |
| BD-05 | Cache miss/corruption — rebuild или явный отказ. Никакого скрытого запуска старого EXE. |
| BD-06 | Профиль DEV, strict RELEASE, hardware acceptance различаются; DEV не может выдать PASS за GPU/Release. |
| BD-07 | Один Cargo workspace, существующий renderer и ABI; не создавать отдельную копию движка ради сборки. |
| BD-08 | Не очищать общий target/SDK при обычной инкрементальной сборке без необходимости. Не удалять пользовательские проекты, resource/cache данных сцены. |
| BD-09 | Незавершённая сборка не публикует success receipt; конкурентный writer не может принять половину записи. |
| BD-10 | Публикация runtime только после проверки полного manifest, происхождения, ABI и соответствующих gates. |
| BD-11 | Сохранять signed/pinned vendor verification, offline policy и явные diagnostic modes. Нет тихого fallback raster-only/native-only. |
| BD-12 | Verify-only не собирает приложение и не запускает его; PREPARE не запускает editor. Pilot остаётся process/session authority. |
| BD-13 | Активные QA и fixtures удаляются только при документированном supersession/equivalent behavior. Не ослаблять проверку для зелёного статуса. |
| BD-14 | Документы CURRENT заменяются новым актуальным состоянием; HISTORY сохраняется отдельно. |
| BD-15 | Любые заявления о скорости и готовности опираются на реальные измерения/приёмку, не source-regex или mock IPC. |

## 3. Слои и ответственность

```
Verified Source Identity + Build Configuration
  -> Build Input Resolver / Dependency graph
  -> Cargo | MSVC | DXC | CMake SDK adapters
  -> Verified Artifact Store (derived, local, versioned)
  -> Staging & QA / Qualification receipt
  -> Runtime Package manifest / Publisher
  -> RW_PILOT Installer / Launch verification
```

Существующий `PREPARE_FOR_RW_PILOT.bat` — переходный composition root. Node orchestration отвечает за ключи, leases, receipts и диагностику, не за компиляцию вместо toolchain. MSVC/DXC/Cargo продолжают быть авторитетными компиляторами. Pilot управляет установкой и запуском; не принимает неутверждённый бинарный пакет. Не вводить вторую систему установки до проверки актуального Pilot contract.

## 4. Identity

- Source identity: полное дерево поставки и точный build stamp. Оно остаётся обязательным для source provenance.
- Component key: policy version, compiler/linker/SDK fingerprints, target arch, feature flags, профиль, transitive sources/includes/manifests/fixtures, exact upstream artifacts, relevant environment/config. Хеш канонического списка; порядок фиксирован. Не хешировать имя RC как замену входов.
- Output identity: canonical relative path, byte length, SHA-256, ABI/format role, dependency receipts. Cache output manifest содержит все обязательные файлы; отсутствие одного — не hit.
- Qualification receipt: профиль, фактически запущенные tests, hardware/environment evidence, outcome, exact build/artifact IDs. `NOT_RUN` отдельно от `PASS`.

Host содержит UI и embedded full SOURCE_IDENTITY; новый build stamp требует обновления host даже при неизменных Rust engine crates. Не обещать zero compile для doc-only change без пересмотра этого контракта. GPU native artifact key не должен зависеть от UI/MD, если они не являются его входами.

## 5. Incremental policy

| Изменение | Целевая инвалидация |
|---|---|
| UI/MD | Host/assets/provenance, не core/renderer при неизменных входах |
| Rust module | Изменённый crate + зависимые crate builds |
| C++ headers/source | Зависимые native targets и link |
| HLSL/includes | Зависимые DXIL/jobs и packaged outputs |
| Lock/config/toolchain/ABI/SDK | Зависимая closure, при неопределённости холодная сборка |
| Ничего | Verify/stage, без компиляции |

RC321 первая консервативная реализация: изолированный DEV Cargo namespace по checkout, core source hashes и toolchain identity, host clean на warm hit. Изменение core создаёт другой namespace; это ещё не per-crate DAG. Legacy/release route сохранён. Полный transitive native cache и проверка external SDK input closure — следующие работы. RC321 success receipt для доверенного локального Cargo target не является пофайловым хешем всех rlib и не допускается как подтверждение binary release.

## 6. Store и безопасность

Производные compiler caches, SDK и staged builds хранятся вне синхронизируемого дерева; default LOCALAPPDATA, управляемый override. Схема версионируется; namespaces не смешивают profile/target/toolchain. Store не авторитет проекта. Writer lease, запись tmp -> проверка -> publish marker; read validates exact manifest. При сбое старый принятый пакет остаётся доступен, но не считается результатом новой сборки. GC отдельно: только доказанно неиспользуемые derived namespaces, dry-run, бюджеты по bytes/age, защита active leases. Никогда не чистить Cargo registry, проекты или vendor package archives автоматически. RC321 автоматический GC не вводит.

Cross-checkout reuse запрещён для Cargo target до отдельной квалификации path-dependent build outputs. Неподдерживаемые Cargo config/wrappers, нестандартные compiler flags — явный отказ experimental route; использовать обычный PREPARE. Toolchain и локальный store доверенные, защита от злонамеренного изменения файлов не заявляется. Для runtime distribution нужна независимая publisher trust boundary, а не только самоподписанный JSON.

## 7. QA registry / docs

Один реестр с test ID, purpose, profile, dependencies, expected evidence, active/superseded/historical. Source, portable C++, native compiler, GPU and Pilot acceptance разделены. DEV-fast быстрый, но сохраняет обязательные public API и validation. RELEASE все действующие функциональные/нативные gates; hardware на поддерживаемой Windows. Historical tests не включаются в обычную поставку, если нет реальных зависимостей. Устранять stale text assertions через проверку текущего контракта и поведенческий oracle, а не удаление защитных проверок. Canonical README/BUILD/HANDOFF/MASTER PLAN обновлять целиком; отдельный history archive.

## 8. Runtime Distribution

Будущий package: EXE, необходимые DLL, DXIL/IBL, runtime dependencies, system resources, Pilot metadata, manifest/provenance/qualification. Не включать Cargo sources, compiler caches, tests, SDK headers или developer docs без необходимости. Пакет подписывается/принимается согласно фактическим RW_PILOT/RPKG contracts; конкретный wire format согласовать и проверить с Pilot. Не менять текущий RPKG contract по догадке. Install: verify archive and manifest -> stage sibling -> verify dependencies/ABI -> atomic activation/rollback -> managed launch. Отсутствие компиляторов на машине художника — обязательный acceptance case. Binary runtime ещё не создан.

## 9. Критерии закрытия

Windows baseline vs optimized: cold source build, повторная forced prepare, UI-only update, Rust/native/shader edit, corrupted cache, offline, failed build, verify-only, independent checkout; реальные timings and sizes. Native Cargo/MSVC/DXC + GPU Raster/RT/Final and Pilot smoke, strict QA, no data migration. Измерить production package install on clean machine without build toolchain. Не объявлять BUILD & DELIVERY 1.0 завершённым до подтверждения. USS I formal gate остаётся открытым, затем Scene Material Graph Stage II. Стандарты RW_RESOURCE_CONTRACT 0.3, RW DESIGN GUIDE 1.4, INTERACTION GUIDE 0.6, Quiet Industrial Design, единственная scene authority и renderer сохраняются.

## Smart DEV default
По согласованию с пользователем verified incremental DEV становится стандартным способом source preparation. Единственные публичные BAT остаются PREPARE_FOR_RW_PILOT и STANDALONE_RUN. Verify-first, точная инвалидация, автоматический профиль, отсутствие ручных команд, отсутствие автоматической очистки кешей. Strict Release и verify-only не переводятся в DEV. Реальная Windows no-argument и cross-RC acceptance OPEN, runtime distribution qualification OPEN. [Acceptance](../current/QUALIFICATION.md).
