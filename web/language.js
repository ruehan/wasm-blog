// Shared by the desktop, the standalone reader and Studio login.
(() => {
  const key = "galpi:language";
  const valid = value => value === "ko" || value === "en";
  const url = new URL(location.href);
  let lang = url.searchParams.get("lang");
  if (!valid(lang)) {
    try { lang = localStorage.getItem(key); } catch {}
  }
  if (!valid(lang)) lang = /^ko(-|$)/i.test(navigator.languages?.[0] || navigator.language) ? "ko" : "en";
  document.documentElement.lang = lang;
  window.switchGalpiLanguage = () => {
    const next = lang === "en" ? "ko" : "en";
    const target = new URL(location.href);
    target.searchParams.delete("lang");
    try { localStorage.setItem(key, next); }
    catch { target.searchParams.set("lang", next); }
    location.replace(target.href);
  };
  const login = document.querySelector('form[action="/studio/login"]');
  const nav = document.querySelector('body > nav');
  if (!login && !nav) return;
  const button = document.createElement("button");
  button.type = "button";
  button.textContent = lang === "ko" ? "English" : "한국어";
  button.onclick = window.switchGalpiLanguage;
  (nav || login.parentNode).append(button);
  if (lang !== "en") return;
  const labels = new Map([
    ["갈피 스튜디오","Galpi Studio"],["관리자 로그인","Admin sign in"],
    ["비밀번호 또는 관리자 키","Password or admin key"],
    ["스튜디오에 설정한 비밀번호 또는 관리자 키를 입력하세요.","Enter your Studio password or admin key."],
    ["30초 후 다시 시도하세요.","Try again in 30 seconds."],
    ["비밀번호 또는 관리자 키를 확인하세요.","Check your password or admin key."],
    ["로그인","Sign in"],["데스크톱으로 돌아가기","Back to desktop"],
    ["갈피","Galpi"],["데스크톱 열기","Open desktop"],["글 모음","Posts"],
    ["아직 공개된 글이 없습니다.","No published posts yet."],
    ["갈피 · 글 모음","Galpi · Posts"],["데스크톱에서 열기 ↗","Open in desktop ↗"]
  ]);
  if (login || !document.querySelector("article")) document.title = (login ? "Admin sign in" : "Posts") + " · Galpi OS";
  for (const element of document.querySelectorAll(login ? "header,h1,label,small,[role=alert],form button,main>a" : "nav,nav a,main>h1,main>p")) {
    for (const node of element.childNodes) {
      if (node.nodeType === 3 && labels.has(node.data.trim())) node.data = labels.get(node.data.trim());
    }
  }
})();
