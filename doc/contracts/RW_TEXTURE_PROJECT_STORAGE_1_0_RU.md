> Действующие дополнения (один экземпляр): [Texture implementation](../architecture/RW_TEXTURE_IMPLEMENTATION_CONTRACTS_1_0_RU.md). При расхождении с текущим USS см. canonical runtime.

# RW_TEXTURE_PROJECT_STORAGE 1.0 — RC255 source candidate

## Ownership (независимо от GPU profile)

- EMBEDDED: проект владеет исходными байтами PNG / процедурными outputs и immutable manifest. Хранилище `.rwptset` остаётся единственным источником. Исходник не кодируется повторно с потерями.
- LINKED: проект владеет только immutable manifest `.rwptset` с абсолютным `externalPath`, размером, SHA-256 исходника, семантикой и параметрами профиля. Оригинальные байты физически не записываются в проект. Ключ — SHA-256 заголовка; для EMBEDDED — SHA-256 полного контейнера. Внешний файл только читается; при изменении digest требуется явное создание новой ревизии. Relink, relative path/search roots и portable source packaging остаются открытыми.
- В обоих случаях готовые DDS/sidecar — собственность проекта. При отсутствии внешнего оригинала существующая совместимая compiled variant остаётся доступной для 3D; Source Viewer / новая компиляция требуют точных исходных байтов. Никакого скрытого refresh.
- Процедурный набор в RC255 всегда EMBEDDED. Draft generator не создаёт постоянные артефакты. Сохранение импортированного PNG выбирает тип явно; LINKED path пока вводится вручную.

## Persistent representation

```text
domains/kernel_max/
  document.json
  textures/settings.json
  textures/production/<bundleKey>.rwptset
  textures/compiled/<bundleKey>/<compileKey>.dds
  textures/compiled/<bundleKey>/<compileKey>.json
  textures/catalog/<bundleKey>.json
```

`settings.json`: `rw.texture.projectSettings/1`, `defaultProfile`: HIGH или BALANCED. Default применяется к новым источникам. Профиль immutable revision `gpuProfile` выбран при IMPORT/LINK/BAKE. Отсутствие профиля в ранее созданном source трактуется как HIGH; переменная процесса больше не участвует. Новый профиль существующего источника требует нового immutable revision; UI recompile existing image не завершён. Компилятор выбирает действительные форматы согласно роли и каналу: HIGH RGBA8_SRGB / RGBA8_UNORM / R8; BALANCED BC7_SRGB / BC5_UNORM / BC4_UNORM. BC5 normal XY, positive Z. Height/Mask без активного слота сохраняются source-only. Ограничения PNG 4096/80 MiB, BC extent кратно четырём, packet 16 images / 512 MiB не изменены.

## Commit и runtime

1. Import или production SAVE проверяет исходник и компилирует canonical supported maps через существующий TextureCompilerService.
2. Authenticated Pilot domain file IO: immutable DDS, затем sidecar как commit marker, с проверкой SHA-256/ACK/readback. Только после этого сохраняется source record. Неуспешная запись может оставить orphan derived files; глобальной транзакции нескольких файлов нет.
3. При назначении дополнительного slot/channel компилируется его вариант до изменения Material Store. Новая authoring операция при ошибке не подтверждается. Existing source revision с отсутствующей variant компилируется при первом использовании, если доступны исходные байты.
4. Runtime строит CompileRequest из проверенных source metadata; strict DDS decoder сверяет каноническое описание, mip layout, payload hashes. Первый read — из проекта, повторный — локальный CAS после сверки commit sidecar. Metadata/verified receipt кешируются в пределах одного authenticated процесса. Внешнее вмешательство в project files во время работы не является поддерживаемым workflow. Project cache portability сохраняется при совпадающем compile key. Compile fingerprint зависит от исходников compiler/decoder/format/encoder, а не всего приложения. Изменение compiler implementation может потребовать rebuild и доступный оригинал.
5. Preview/Raster/DXR/FINAL используют общий packet; mapping не является основанием для перекомпрессии. Live generator draft HIGH. Дополнительные saved variants могут компилироваться по запросу.

## UI и удаление

- Project default и override нового источника. IMPORT PNG · EMBEDDED / LINK PNG · EXTERNAL. Карточка/Inspector: ownership, profile, реальный формат из committed sidecar, source bytes, compiled payload bytes, mips; NOT COMPILED / DDS MISSING не выдаются за compressed. GPU residency не утверждается по наличию DDS.
- REMOVE FROM SCENE — только authoring reference. ARCHIVE — скрывает запись без удаления. DELETE EMBEDDED — удаляет проектный оригинал, compiled variants и catalog metadata. UNLINK — только запись и принадлежащие проекту derived files. Никогда не вызов filesystem remove по externalPath.
- Main authority проверяет текущую сцену и Undo/Redo; Host проверяет сохранённый document.json. При наличии ссылок удалить нельзя. После удаления ссылок сохранить и открыть заново для очистки History. Удаление permanent, явно подтверждаемое, не Undo. Полный межграфовый dependency ledger будет добавлен до введения Graph dependencies (T5). Многофайловое удаление не атомарно; ошибки сообщаются явно.

## Незавершённое / acceptance

Source candidate: нет Cargo/MSVC/DXC/Windows/Pilot runtime/D3D12 квалификации в среде разработки. HIGH по умолчанию до BC quality/performance acceptance. Source/Compiled/Difference/Mip Inspector, recompile существующего изображения, полноценный COMPACT source reduction, explicit relink/roots, native path chooser, garbage collection и GPU residency остаются открытыми. Не путать LINKED с COMPACT. Большая суммарная внешняя библиотека допустима концептуально, но действующие лимиты отдельных файлов и сцены не сняты. T4 после проверки этой сборки и BC pipeline.
