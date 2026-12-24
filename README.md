# 갈피 OS

Rust와 WebAssembly로 만든 개인 블로그용 데스크톱이다. 글 서랍과 리더를 독립적인 창으로 띄운다. 글 세 편은 창 조작과 한글 표시를 시험하기 위한 예시다.

## 실행

Rust stable 1.88 이상과 Node.js 20 이상에서 아래 명령으로 로컬 서버를 시작한다. `wasm-bindgen-cli` 버전은 Cargo.lock과 일치해야 한다.

```sh
rustup target add wasm32-unknown-unknown
cargo install --locked wasm-bindgen-cli --version 0.2.105
./build.sh
node server.mjs
```

[홈](http://127.0.0.1:4173/) 또는 [두 번째 글](http://127.0.0.1:4173/posts/walk/)을 연다. 포트를 바꾸려면 `node server.mjs 8080`처럼 지정한다. 서버 모듈에 브라우저 파일이 포함되므로 코드 변경 후에는 빌드와 서버 시작을 다시 한다.

## 커널과 앱 실행

[커널](src/kernel.rs)은 클라이언트 Wasm 안에서 wasmi를 실행한다. [빌드 스크립트](build.rs)가 [글 서랍](apps/files.rs)과 [리더](apps/reader.rs)를 별도 Wasm 파일로 컴파일한 뒤 클라이언트에 포함한다. 네이티브 테스트에도 `wasm32-unknown-unknown` 타깃이 필요하다.

- 앱마다 독립적인 인스턴스, 선형 메모리와 PID가 있다. 각 이벤트에 20,000 fuel을 배정한다. 이벤트 큐는 순서대로 실행하고, 처리 중 오류가 나면 해당 앱의 변경을 버리고 실행을 중단한다.
- 앱은 [정수 기반 호출 규약](apps/abi.rs)을 통해서만 커널에 요청한다. 글 서랍이 문서 번호를 전송하면 커널이 리더의 큐에 열기 요청을 전달한다. 리더가 종료된 상태라면 새 인스턴스에서 처리한다.
- 독 첫 아이콘 또는 갈피 메뉴의 **작업 관리자**에서 PID, 선형 메모리 크기, 처리한 이벤트 수를 확인한다. 최소화하면 프로세스를 유지하고 닫으면 메모리를 해제한다. 다시 실행할 때 새 PID를 부여한다.
- 현재 앱 분리는 탐색과 읽기 상태 및 명령 처리까지 적용했다. 파일 데이터, Markdown 해석, 창 그리기, 스크롤 위치와 책갈피 저장은 공통 시스템이 맡는다. 현재는 빌드에 포함된 두 앱만 실행한다.

## 글 추가

`content/posts/` 아래에 UTF-8 Markdown 파일을 저장하고 페이지를 새로고침한다. 서버를 재시작하거나 Wasm을 다시 빌드할 필요가 없다. 예를 들어 `content/posts/notes/winter.md`의 주소는 `/posts/notes/winter/`가 된다.

```md
---
date: 2026-12-24
tag: 일상
---
# 겨울 산책

오늘은 강을 따라 걸었다.

![저녁 산책](../../images/walk.png)

[지난 산책](../walk.md)
```

- 첫 번째 H1을 제목으로 사용한다. 생략하면 파일 이름이 제목이 된다. 선택 항목인 `date`와 `tag`는 위 형식으로 적는다. 전체 목록은 날짜 내림차순이며 날짜가 없으면 뒤에 표시한다.
- 소제목, 문단, 기본 목록, 코드 블록, 로컬 PNG, 다른 글과 HTTP(S) 링크를 지원한다. 링크와 이미지는 독립된 블록으로 표시하므로 별도 문단으로 작성하는 편이 좋다. 외부 링크는 새 탭에서 열린다.
- **공개할 파일만** `content/`에 둔다. 숨김 항목과 심볼릭 링크를 제외한 모든 `.md`와 `.png`가 한 묶음으로 내려간다. 시작할 때 모든 글과 이미지를 메모리에 올리므로 작은 개인 블로그를 전제로 한다.
- 글 서랍에서 **폴더**를 누른 뒤 `posts`를 열어 하위 폴더로 이동한다. 상단 화살표로 한 단계 올라가고 **전체**로 돌아온다. 목록이 길어지면 하단 화살표로 페이지를 넘긴다. 책갈피는 새로고침하면 초기화된다.

## 조작

| 동작 | 방법 |
| --- | --- |
| 창 포커스 | 창을 누르거나 Alt+1로 글 서랍, Alt+2로 리더 열기 |
| 창 배치 | 가운데 경계를 끌어 비율 변경. 제목 표시줄을 끌어 자유 배치. 가장자리와 모서리로 크기 조절 |
| 자동 배치 전환 | 하단 독의 보라색 버튼 또는 Alt+T |
| 최대화와 복원 | 제목 표시줄 두 번 클릭 또는 Alt+Enter |
| 최소화와 다시 열기 | Alt+M 후 하단 독의 앱 아이콘 선택 |
| 바탕화면 보기와 복원 | Alt+D |
| 글 이동과 스크롤 | 좌우 방향키로 글 이동. 위아래 방향키, 휠, 터치로 본문 스크롤 |
| 창 정돈과 재시작 | 왼쪽 위 갈피 OS 메뉴. Esc로 메뉴 닫기 또는 드래그 취소 |
| 테마와 창 애니메이션 | 오른쪽 위 빠른 설정 |

너비가 672px 미만이면 한 번에 한 창만 표시한다. 하단 독으로 앱을 전환한다. 브라우저가 일부 단축키를 먼저 처리할 수 있다.

## 구조

- [서버 진입점](src/gateway.rs)이 HTTP 메서드와 경로를 판정하고 응답을 고른다. [Node 호스트](server.mjs)는 로컬 HTTP 전송, 디스크 읽기와 Wasm 실행을 맡는다. 공개용 WASI HTTP 서버는 후속 작업이다.
- [클라이언트](src/lib.rs)가 부팅, 입력, 다시 그리기를 조율한다. [창 관리자](src/wm.rs)가 좌표, 포커스, 배치, 애니메이션을 계산한다.
- [화면 구성](src/ui.rs)과 [그래픽](src/graphics.rs)은 tiny-skia와 cosmic-text로 Wasm 메모리에 그린다. [브라우저 어댑터](web/host.js)는 입력, 주소 기록, 접근성 버튼과 출력 장치를 연결한다. WebGPU가 없으면 Canvas 2D로 같은 픽셀을 표시한다.
- [경로 처리](src/routes.rs)를 서버와 클라이언트가 공유한다. [읽기 전용 파일 시스템](src/content.rs)이 파일 묶음을 받아 Markdown을 분석하고 PNG를 디코딩한다.
- [디자인 시스템](src/design.rs)이 테마 색상, 버튼 상태, 모서리 반경과 본문 간격을 정한다. 상단 패널과 독, 메뉴는 Wasm에서 뒤쪽 화면을 축소해 흐리게 만든 뒤 반투명 색을 입힌다.
- [기획서](PLAN.md)와 [이전 시안](concept/)은 별도로 보관한다. 공개 배포 자동화와 영구 저장은 아직 구현하지 않았다.

## 검증

```sh
cargo fmt --check
cargo test --locked
cargo clippy --all-targets --locked -- -D warnings
```

글꼴은 [Pretendard 1.3.9](https://github.com/orioncactus/pretendard/releases/tag/v1.3.9)에서 현대 한글 11,172자와 라틴 문자, 기호를 추려 Galpi Sans로 이름을 바꿨다. [SIL Open Font License](assets/FONT-LICENSE.txt)를 따른다. 해당 범위 밖의 문자는 `assets/subset.py`에 범위를 추가하고 fonttools가 설치된 Python으로 프로젝트 루트에서 `python3 assets/subset.py /path/to/pretendard/dist/web/static/woff` 실행 후 다시 빌드한다.
