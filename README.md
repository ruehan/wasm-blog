# 갈피 OS

Rust와 WebAssembly로 만든 개인 블로그용 데스크톱의 첫 구현이다. 글 서랍과 리더를 독립적인 창으로 띄운다. 글 세 편은 창 조작과 한글 표시를 시험하기 위한 예시다.

## 실행

Rust stable 1.88 이상과 Node.js 20 이상에서 아래 명령으로 로컬 서버를 시작한다. `wasm-bindgen-cli` 버전은 Cargo.lock과 일치해야 한다.

```sh
rustup target add wasm32-unknown-unknown
cargo install --locked wasm-bindgen-cli --version 0.2.105
./build.sh
node server.mjs
```

[홈](http://127.0.0.1:4173/) 또는 [두 번째 글](http://127.0.0.1:4173/posts/walk/)을 연다. 포트를 바꾸려면 `node server.mjs 8080`처럼 지정한다. 서버 모듈에 브라우저 파일이 포함되므로 코드 변경 후에는 빌드와 서버 시작을 다시 한다.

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

- [서버 진입점](src/gateway.rs)이 HTTP 메서드와 경로를 판정하고 응답을 고른다. [Node 호스트](server.mjs)는 로컬 HTTP 전송과 Wasm 실행을 맡는다. 공개용 WASI HTTP 서버는 후속 작업이다.
- [클라이언트](src/lib.rs)가 부팅, 입력, 다시 그리기를 조율한다. [창 관리자](src/wm.rs)가 좌표, 포커스, 배치, 애니메이션을 계산한다.
- [화면 구성](src/ui.rs)과 [그래픽](src/graphics.rs)은 tiny-skia와 cosmic-text로 Wasm 메모리에 그린다. [브라우저 어댑터](web/host.js)는 입력, 주소 기록, 접근성 버튼과 출력 장치를 연결한다. WebGPU가 없으면 Canvas 2D로 같은 픽셀을 표시한다.
- [기획서](PLAN.md)와 [이전 시안](concept/)은 별도로 보관한다. 글 발행, 가상 파일 시스템과 영구 저장은 아직 구현하지 않았다.

## 검증

```sh
cargo fmt --check
cargo test --locked
cargo clippy --all-targets --locked -- -D warnings
```

글꼴은 [Pretendard 1.3.9](https://github.com/orioncactus/pretendard/releases/tag/v1.3.9)에서 예시 화면의 문자만 추려 Galpi Sans로 이름을 바꿨다. [SIL Open Font License](assets/FONT-LICENSE.txt)를 따른다. 새 글자를 추가할 때는 fonttools가 설치된 Python으로 프로젝트 루트에서 `python3 assets/subset.py /path/to/pretendard/dist/web/static/woff` 실행 후 다시 빌드한다.
