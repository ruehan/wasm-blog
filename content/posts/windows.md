---
series: 갈피 OS 제작기
part: 1
series_intro: 창을 나누고 글을 열어 화면에 그리기까지, 갈피의 안쪽을 살펴봅니다.
series_complete: false
section: dev
date: 2026-11-24
tag: 제작기
---
# 창을 나누는 기준

![창을 나누는 기준](../images/windows.png)

처음에는 화면을 반으로 나눴다. 며칠 읽다 보니 제목은 짧고 문장은 길었다. 이제 목록은 조금만 남겨 두고 글에 넓은 자리를 준다.

두 창 사이를 잡아 움직여 보면 각자의 편한 자리가 있다. 이 작은 데스크톱을 만드는 동안 가장 자주 만졌던 부분이다.

## 두 창의 비율

```rust
let reader = width - drawer - gap;
```

[WebAssembly](https://webassembly.org/)
