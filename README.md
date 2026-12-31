# Galpi OS

**한국어** · [English](README.en.md)

Rust와 WebAssembly로 만든 데스크톱형 개인 블로그입니다. 서킷 위 작업실을 누르면 개발 노트가 열리고, 피트를 누르면 직접 모델링한 레이싱 카를 볼 수 있습니다. 글과 사진, 음악, 3D 작업을 각각 하나의 앱으로 만들었습니다.

[데스크톱 열기](https://wasm-blog.vercel.app/) · [영어로 열기](https://wasm-blog.vercel.app/?lang=en) · [글만 읽기](https://wasm-blog.vercel.app/read/) · [RSS](https://wasm-blog.vercel.app/feed.xml)

[![Galpi OS 바탕화면. 서킷을 달리는 세 대의 차량과 작업실, 관제탑, 피트, 하단 앱 독](docs/galpi-desktop.jpg)](https://wasm-blog.vercel.app/)

**차량을 한 대 눌러 보세요.** 열린 창이 없는 바탕화면에서 카메라가 그 차를 따라갑니다. 다른 차를 누르면 추적 대상이 바뀌고, 빈 곳을 누르거나 `Esc`를 누르면 서킷 전체가 보입니다.

## 서킷에서 열 수 있는 앱

| 바탕화면 | 앱 | 주요 기능 |
| --- | --- | --- |
| 작업실 | [개발 노트](https://wasm-blog.vercel.app/dev/) | 분류와 시리즈로 글 찾기, 목차로 이동하기, 집중해서 읽기 |
| 카메라 | [갤러리](https://wasm-blog.vercel.app/gallery/) | 지도에서 촬영 장소와 연도별로 사진을 탐색하고 앨범으로 이동하기 |
| 턴테이블 | [음악](https://wasm-blog.vercel.app/music/) | YouTube 곡과 곡 사이에 배치한 선곡 이야기 읽기 |
| 피트 | [개러지](https://wasm-blog.vercel.app/garage/) | 차량별 4K 렌더와 실시간 3D 모델 비교하기 |
| 관제탑 | [프로필](https://wasm-blog.vercel.app/profile/) | 경력, 기술, 개발 방식과 모터스포츠 등 여섯 개 섹션 둘러보기 |

첫 방문에는 브라우저의 기본 언어가 한국어면 한국어로, 그 외에는 영어로 시작합니다. 잠금화면이나 빠른 설정에서 고른 언어는 브라우저에 저장됩니다. [Wasm 화면](src/lang.rs)과 [스튜디오·로그인·읽기 전용 페이지](web/language.js)가 같은 설정을 사용합니다. 프로필은 [한국어](content/profile.json)와 [영어](content/profile.en.json) 본문을 따로 관리하고, 작성한 게시물은 원문으로 표시합니다.

## Wasm 안에서 Wasm 앱 실행하기

브라우저가 실행하는 첫 번째 Wasm 모듈은 데스크톱입니다. 그 안에서 Rust로 작성한 [커널](src/kernel.rs)이 `wasmi`를 이용해 [앱별 Wasm 모듈](apps/)을 실행합니다. [빌드 스크립트](build.rs)가 12개 앱을 각각 컴파일합니다.

예를 들어 파일 앱에서 Markdown 문서를 열면 다음 과정을 거칩니다.

1. [파일 앱](apps/files.rs)이 선택한 파일 번호를 커널에 전달합니다.
2. 커널이 [가상 파일 시스템](src/vfs.rs)에서 문서를 찾고 리더의 이벤트 큐에 `OPEN` 메시지를 넣습니다.
3. [리더](apps/reader.rs)는 `READ` 요청에 성공하면 현재 문서 번호를 자신의 선형 메모리에 기록합니다. 데스크톱은 [Markdown을 해석한 결과](src/content.rs)를 바탕으로 본문과 목차를 그립니다.
4. [창 관리자](src/wm.rs)는 두 창을 함께 표시합니다. [타일링 알고리즘](src/tiling.rs)이 화면 비율과 각 창의 최소 크기를 고려해 좌우 또는 상하 분할을 결정합니다.

앱을 최소화하면 PID와 메모리가 유지됩니다. 닫았다가 다시 실행하면 새 PID가 할당됩니다. 커널은 [공통 호출 규약](apps/abi.rs)을 통해 앱의 요청을 받고, 이벤트마다 실행 예산을 20,000 fuel로 제한합니다. 처리에 실패하면 해당 이벤트의 변경을 버리고 그 앱을 중단합니다.

## 움직이는 배경과 창을 따로 그리는 이유

차량은 계속 달리지만 그 위에 열린 글은 스크롤하기 전까지 같은 화면입니다. Galpi OS는 서킷과 데스크톱을 별도 레이어로 나눠 각자 필요한 시점에 갱신합니다.

### 서킷 · WebGL 2

[Rust 코드](src/circuit.rs)가 코스와 차량의 3D 형상, 주행 위치, 추적 카메라를 계산합니다. [WebGL 렌더러](web/circuit.js)는 시점이 고정돼 있을 때 배경의 색상과 깊이 정보를 저장해 둡니다. 다음 프레임에는 차량만 다시 그려도 다리 아래로 들어간 차가 자연스럽게 가려집니다.

배경의 갱신 빈도는 창이 **실제로 트랙을 얼마나 가리는지**에 따라 달라집니다. 화면에 투영한 코스 위의 지점을 검사하므로 여러 창이 같은 곳을 덮어도 한 번만 셉니다.

| 화면 상태 | 서킷의 목표 갱신 빈도 |
| --- | ---: |
| 트랙이 모두 보일 때 | 120 fps |
| 일부가 가려지거나 차량을 추적할 때 | 60 fps |
| 절반 이상 가려질 때 | 30 fps |
| 개러지를 열거나 창을 최대화했을 때 | 일시 정지 |

실제 프레임 속도는 기기와 디스플레이에 따라 달라집니다. 브라우저 탭이 숨겨져 있을 때도 애니메이션을 멈춥니다.

### 데스크톱 · WebGPU

[브라우저 어댑터](web/host.js)는 시작할 때 데스크톱 Wasm과 공개 콘텐츠 묶음인 `/volume`을 병렬로 불러옵니다. 준비 중에는 [부팅 애니메이션](web/index.html)을 표시하고, 홈에서는 [잠금화면](src/lock.rs)으로 이어집니다.

Rust가 만든 그리기 명령은 [WebGPU 워커](web/scene.js)가 `OffscreenCanvas`에서 합성합니다. [텍스트 렌더러](src/gpu.rs)는 디스플레이 픽셀 배율에 맞춰 그린 글자를 텍스처에 모아 재사용합니다. 창의 내용이 그대로라면 애니메이션 중에는 기존 텍스처의 위치와 크기만 바꿉니다.

WebGPU를 사용할 수 없거나 GPU 연결이 끊기면 [CPU 합성기](src/compositor.rs)가 `tiny-skia`로 화면을 그립니다. 실행 중인 앱과 작업 상태는 유지됩니다.

## 개러지 · 4K 렌더와 실시간 3D

[![개러지 차량 앨범. 르망 피트 레인의 Genesis GMR-001과 랠리 재팬 서비스 파크의 Hyundai i20 N Rally1 Hybrid](docs/galpi-garage.jpg)](https://wasm-blog.vercel.app/garage/)

- [Hyundai Elantra N TCR #831 · #105 · #33](garage/elantra-n-tcr/car.json) — 뉘르부르크링 24시, 마카오, IMSA 캐나다 사양을 같은 각도에서 전환하며 비교할 수 있습니다.
- [Genesis GMR-001 #17](garage/gmr-001/car.json) — 르망 피트 레인에서 르망 전용 리버리와 시즌 리버리를 같은 네 가지 구도로 비교할 수 있습니다.
- [Hyundai i20 N Rally1 Hybrid #11](garage/rally-japan/car.json) — 랠리 재팬 서비스 파크를 재현했습니다. 네 장의 렌더를 확대하거나 360° 모드에서 차량과 정비 공간을 둘러볼 수 있습니다.

차량 데이터는 부팅용 `/volume`과 분리했습니다. [빌드 단계](scripts/build-garage.mjs)에서 표지와 썸네일을 만들고, [앨범](web/collection.js)에서 차량을 선택하면 전용 뷰어를 엽니다. 360° 모드에 들어갈 때 차량과 주변 환경의 메시를 불러오고, 목록으로 돌아가면 뷰어 문서를 닫아 그래픽 리소스를 정리합니다.

## 스튜디오에서 방문자 화면까지

[스튜디오](web/studio.js)는 글, 앨범, 음악 큐레이션을 편집하고 발행하는 앱입니다. 저장과 발행을 분리해 공개 중인 글을 계속 수정할 수 있습니다.

**저장과 복원** · 서버에 저장할 때마다 Neon PostgreSQL에 새 버전이 생깁니다. 공개본이 `v2`인 글을 `v3`로 저장해도 방문자는 계속 `v2`를 읽습니다. [버전 비교](src/revision.rs)는 원문을 줄 단위로 보여주며, 복원하면 선택한 버전의 원문과 사진을 새 버전으로 저장합니다.

**사진과 위치** · 원본은 비공개 Vercel Blob에 보관합니다. [공개 사본을 만들 때](publication.mjs) 사진 방향을 보정하고 EXIF를 제거합니다. 지도에 표시할 위치는 [사진별로](web/places.js) 비공개, 가까운 도시 중심, 정확한 좌표 중에서 선택합니다. 위치를 공개할 때는 선택한 정보만 앨범에 별도로 기록합니다.

**발행과 예약** · 편집기 미리보기와 발행 API가 [같은 Rust 검증 코드](src/draft.rs)를 사용합니다. 공개할 버전과 파일 목록은 [하나의 트랜잭션](db/postgres.mjs)으로 기록합니다. 예약 시각이 되면 [PostgreSQL 뷰](db/migrations/005_management.sql)가 조회 시각에 맞는 버전을 반환합니다.

**배포 없이 갱신** · Vercel의 [방문자 API](api/public.mjs)는 같은 발행본을 데스크톱과 웹 문서에 제공합니다. 데스크톱은 `/volume`을 읽고, 이후 [서비스 워커](web/sw.js)가 파일별 해시를 비교해 변경분만 받습니다. [서버의 Wasm 게이트웨이](src/gateway.rs)는 같은 데이터로 [읽기 전용 HTML](https://wasm-blog.vercel.app/read/), [RSS](https://wasm-blog.vercel.app/feed.xml), [사이트맵](https://wasm-blog.vercel.app/sitemap.xml), 공유용 미리보기 이미지를 만듭니다.
