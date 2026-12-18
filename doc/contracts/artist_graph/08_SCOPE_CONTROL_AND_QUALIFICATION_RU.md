# 08 — SCOPE CONTROL, DEVELOPMENT & QUALIFICATION 5.1

**История редакции 5.1:** при расхождении целевых требований действует нормативное дополнение в конце документа и новые контракты 09 (PCS) / 10 (Graph Workspace Foundation). Сведения о текущей реализации /0.3 и /3 остаются AS-IS; не считать новым wire или PASS.

## 1. Правила разработки

Clean означает отсутствие новых дублирующих policy, proof shells, временных флагов и мёртвого кода, а не переписывание инфраструктурных readers. Не переносить S1–S13. Сохранять доменные форматы и математические kernels, не legacy authoring nodes/recipes. Удалить superseded authoring nodes, obsolete readers/aliases и старый shipped Generator catalog после перевода зависимостей на новую палитру, сохраняя действующие mathematical/runtime regressions. Тесты не менять только ради зелёного отчёта; изменение expected behavior должно вытекать из утверждённого contract. Никаких скрытых mock runtimes, placeholder nodes, silent fallback. Не менять protected files по 00/09 без явного согласования (GPU capacity II — отдельно согласованный workstream, конкретный design всё равно reviewed).

## 2. Вертикальные gates вместо серий инфраструктурных итераций

До начала: baseline 0 (R01–R05). Для каждого функционального среза: исходный воспроизводимый artist scenario → минимальная реализация в обоих действующих editors → actual native test и ordinary Windows UI → regression unchanged functions → решение proceed/stop. Сначала 3–5 representative ops, не массовый перенос каталога. Если не работает basic Box, material assignment, save/open или одна из рабочих сред, исправить blocker или вернуться к последней принятой базе. Не наращивать компоненты вокруг неисправного prototype. Нельзя считать source count, generated descriptor count, число IPC или mock tests критериями progress. Никаких отдельных managed/candidate launch flags.

Один FULL SOURCE candidate на завершённый функциональный блок; внутренние коммиты — не пользовательские releases. Если требуется пользовательская проверка, предоставлять обычный installable candidate со строго указанным открытым gate, не новую архитектуру. Если сборка сломана, следующий шаг только hotfix или rollback, не feature expansion. Не требовать ручной очистки кешей или нестандартного запуска. Launch подтверждает только запуск, не все тесты. No native compiler/Windows/GPU → NOT RUN, не PASS; не заменять native test JS mock.

## 3. Acceptance matrix

Нормативная машиночитаемая матрица `../../registers/ACCEPTANCE_MATRIX.json`: R01–R05 baseline; A01–A13 block I; B01–B13 block II; C01–C06 block III; D01–D02 IV; E01–E05 сквозные gates, применимые к каждому блоку, финальный повтор в VI RT & FINAL PRODUCTION. Идентификаторы A–E сохранены где применимо, A10 требует round-trip новых документов и explicit rejection неподдерживаемого legacy authoring без миграции; A11/A12 защищают реальный end-to-end и штатную сцену. B09–B12 перенесены из RC356 amendment. Baseline отмечен user-confirmed без независимых Windows/GPU логов; новые функциональные gates not_run, evidence null. Сценарии допускают несколько независимых fixtures; для каждой указывать actual input, expected predicate, measured outcome, platform/backend, revision, logs/screenshots, failure. Для baseline use same fixtures before/after. A02–A04/A11 требуют native actual result, не synthetic image. B06/B09–B12 hardware proof; C02 actual previews plus numeric/visual predicates and 100% coverage; C03 new professional library; C06 no old shipped Generator assets or legacy authoring shims. Проверить unsupported/needsInformation negative cases. R gates повторять после каждого блока, A gates после II–V. IV утверждён как обязательное направление; D/T gates обязательны. Deferred только по отдельному решению, не claim pass.

## 4. Performance discipline

Baseline RC356: same scene, hardware, quality, resolution, warmed/cold, same gesture. Record native eval/compile/CAS hits/upload/GPU pass/input→present separate, p50/p95 over sample count, RAM/VRAM. Reduced node count/source tests ≠ improved latency. Measure 10/50/100 materials/owners, shared/independent sources, near/over limits, frozen FINAL and cancel. No hidden downsampling. GPU capacity mandatory II; no new ABI or number without design review. Широкая regression/fault recovery — сквозная проверка с финальным повтором в V, не postponement II. Document thresholds against actual baseline, no invented FPS.

## 5. Release / docs

Before packaging record modified/added/deleted source paths; protected-file diff against baseline and explicit approved exceptions; verify ordinary PREPARE, exact manifest, Cargo.lock/SDK/ABI identities, ZIP CRC/SHA. Update one MASTER_PLAN, BUILD, HANDOFF, QUALIFICATION and relevant contracts/registers in place, never per-RC history. Keep only current docs and active tests; keep numerical oracle provenance outside production catalog as needed. Existing docs from independent infrastructure remain authoritative. Reports distinguish JS/source, native Rust/C++/DXC, Windows UI, GPU/Present and performance. No unsupported pass claims. Current package is design only.

III обязателен: отсутствие новой библиотеки или хотя бы одного непокрытого активного элемента итоговой палитры/функции блокирует завершение. R03 повторяет тот же workflow на новых graph fixtures, а не требует совместимости старых файлов. A13/B13 проверяют ревизию и очистку палитры, C06 проверяет production asset closure и отсутствие legacy loaders.

Работа только в обычном Pilot. Один FULL SOURCE на функциональный блок, не пользовательские микропоставки. При открытых решениях по палитре/семантике — обязательная остановка до согласования (10). Текущий gate D5 относится только к существующим authoring records и native lowering. Не вводить новые acceptance mini-releases; всё квалифицируется в составе I.

## Master Plan 5.1 — нормативное дополнение

Master 5.1: R unchanged, new U01–U08 (I-A) before any PCS implementation, P01–P08 + A01–A13 (I-B), then B/C/D/E unchanged. One FULL SOURCE candidate per large functional block, no micro RCs. No PASS carried forward to new gates. Paths in doc/registers. Qualification docs distinguish source evidence from actual native/Windows/GPU. Documentation-only patch not a build.

## Master Plan 5.3 — действующее уточнение

R/E every applicable block; residual U/R entry I-B, A/P core exit, advanced A subcases II. B/M/O II; C III; D/T IV now required; V01–V07 V; F01–F09 VI and final R/E. One FULL SOURCE per completed block; blocker hotfix only, no implicit waiver. See [Master Plan](../../architecture/MASTER_PLAN.md), [current contract index](../../current/CONTRACT_INDEX.md), [acceptance matrix](../../registers/ACCEPTANCE_MATRIX.json). 5.3 supersedes roadmap conflicts; AS-IS statements retain original provenance.
