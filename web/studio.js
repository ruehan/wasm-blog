const uiText = (ko, en) => globalThis.document?.documentElement?.lang === "en" ? en : ko;
import { compose, serializeDraft } from "./compose.js";
import * as wasm from "/galpi.js";
const { draft_preview } = wasm;
// The desktop owns the guest and its layout. Only native text, file and
// network operations live in this adapter. Do not instantiate the OS again.
export async function mount(host, select, signOut) {
  const surface = host.attachShadow({ mode: "open" });
  const response = await fetch("/studio/surface");
  if (!response.ok) throw Error(uiText("스튜디오를 열 수 없습니다.", "Could not open Studio."));
  const blobs = response.headers.get("X-Galpi-Media") === "blob";
  const storage = response.headers.get("X-Galpi-Storage") || uiText("서버", "Server");
  surface.innerHTML = await response.text();
  // Translate only the empty template, before any draft or user data is mounted.
  if (document.documentElement.lang === "en") {
    const labels = {
      "콘텐츠 관리": "Content",
      "새로고침": "Refresh",
      "닫기": "Close",
      "모든 종류": "All types",
      "개발 노트": "Dev Notes",
      "사진 앨범": "Albums",
      "음악": "Music",
      "전체": "All",
      "공개": "Public",
      "비공개": "Private",
      "작성 중": "Editing",
      "발행 예약": "Scheduled",
      "휴지통": "Trash",
      "최근 수정순": "Newest first",
      "오래된순": "Oldest first",
      "제목순": "Title",
      "편집기로 열기": "Open in editor",
      "예약 취소": "Cancel schedule",
      "휴지통으로": "Move to trash",
      "비공개로 복구": "Restore as private",
      "수정 이력": "Version history",
      "이 버전으로 새 초안 만들기": "Create a draft from this version",
      "발행 관리": "Publishing",
      "예약 발행 · 기기의 현지 시각": "Schedule · Local time",
      "예약": "Schedule",
      "비공개 전환": "Make private",
      "발행": "Publish",
      "사진 보관함": "Photo library",
      "기기에서 추가": "Add from device",
      "선택한 사진 넣기": "Insert selected photos",
      "＋ 새로 쓰기": "＋ New",
      "원문": "Source",
      "사진 추가": "Add photos",
      "사진 위치": "Location",
      "내보내기": "Export",
      "로컬 발행": "Publish locally",
      "저장된 초안": "Saved drafts",
      "불러오기": "Load",
      "편집기 준비 중…": "Preparing editor…",
      "비공개 초안": "Private draft",
      "제목 또는 파일 이름 검색": "Search title or filename",
      "콘텐츠 검색": "Search content",
      "종류": "Type",
      "상태": "Status",
      "정렬": "Sort",
      "콘텐츠 목록": "Content list",
      "비교할 버전": "Version to compare",
      "원문 비교": "Compare source",
      "파일 이름": "Filename",
      "주소 자동 생성": "Automatic URL",
      "주소에 사용할 이름 · 비워 두면 자동 생성": "Name for URL · Leave blank to generate",
      "서버 초안": "Server drafts",
      "원문 편집": "Edit source",
      "미리보기": "Preview"
    };
    for (const el of surface.querySelectorAll("*")) {
      for (const attr of ["aria-label", "title", "placeholder"]) {
        const value = el.getAttribute(attr);
        if (Object.hasOwn(labels, value)) el.setAttribute(attr, labels[value]);
      }
      for (const node of el.childNodes) {
        if (node.nodeType === 3 && Object.hasOwn(labels, node.data.trim())) node.data = labels[node.data.trim()];
      }
    }
  }
  const $ = (selector) => surface.querySelector(selector);
  const kinds = ["posts", "gallery", "music"];
  let kind = kinds[0];
  const source = $("#source"),
    slug = $("#slug"),
    preview = $("article");
  const status = $("#status"),
    publish = $("#publish"),
    download = $("#download");
  const online = storage === "Neon";
  const manage = $("#manage"),
    release = $("#release"),
    makePublic = $("#makePublic"),
    makePrivate = $("#makePrivate");
  publish.hidden = online;
  manage.hidden = !online;
  $("#libraryButton").hidden = !online;
  $(".draft").hidden = online;
  const today = new Date().toLocaleDateString("sv-SE");
  const templates = {
    posts: "---\ndate: " + today + "\nsection: dev\n---\n# \n\n",
    gallery: "\n\ndate: " + today + "\n",
    music: JSON.stringify({ title: "", date: today, blocks: [] }, null, 2),
  };
  const extensions = { posts: ".md", gallery: ".txt", music: ".json" };
  // Keep the local working copy separate from explicit server saves.
  const library = $("#drafts"),
    openDraft = $("#open"),
    notice = $("#notice");
  let busy = false;
  function controls() {
    openDraft.disabled = busy || !library.value;
    library.disabled = busy;
    manage.disabled = busy;
    $("#libraryButton").disabled = busy;
    $("#browse").disabled = busy;
    $("#places").disabled = busy;
    $("#fresh").disabled = busy;
  }
  library.onchange = controls;
  const drafts = new Map(),
    urls = new Map();
  const db = await new Promise((resolve) => {
    const request = indexedDB.open("galpi-studio", 1);
    request.onupgradeneeded = () => request.result.createObjectStore("drafts");
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => resolve(null);
  });
  for (const key of Object.keys(templates)) {
    const saved =
      db &&
      (await new Promise((resolve) => {
        const req = db.transaction("drafts").objectStore("drafts").get(key);
        req.onsuccess = () => resolve(req.result);
        req.onerror = () => resolve(null);
      }));
    drafts.set(key, saved || { text: templates[key], slug: "", files: {} });
  }
  function persist(key, draft) {
    if (db && host.isConnected) {
      const tx = db.transaction("drafts", "readwrite");
      tx.objectStore("drafts").put(draft, key);
      tx.onabort = () => {
        status.textContent = uiText("자동 저장 실패 · 내보내기로 원문을 보관하세요.", "Autosave failed · Export a copy of your source.");
      };
    }
  }
  function filename() {
    return slug.value + extensions[kind];
  }
  function update(save = true) {
    const key = kind,
      draft = drafts.get(key);
    if (
      save &&
      !slug.value &&
      !draft.savedSlug &&
      source.value !== templates[key] &&
      surface.activeElement !== slug
    ) {
      generateSlug();
    }
    draft.text = source.value;
    draft.slug = slug.value;
    for (const [id, file] of Object.entries(draft.files)) {
      if (!draft.text.includes("images/" + id)) {
        if (urls.has(id)) URL.revokeObjectURL(urls.get(id));
        urls.delete(id);
        delete draft.files[id];
      } else if (!urls.has(id)) urls.set(id, URL.createObjectURL(file));
    }
    if (save) persist(key, draft);
    if (online)
      manage.textContent =
        draft.revision &&
        draft.savedSlug === draft.slug &&
        draft.savedText === draft.text
          ? uiText("발행 관리", "Publishing")
          : uiText("저장 후 발행 관리", "Save and publish options");
    try {
      const html = draft_preview(key, draft.slug || "draft", draft.text);
      const fragment = document.createElement("template");
      fragment.innerHTML = html;
      for (const img of fragment.content.querySelectorAll("img")) {
        const file = img.getAttribute("src").split("/").at(-2);
        if (draft.files[file]) {
          img.src = urls.get(file);
        }
      }
      preview.replaceChildren(fragment.content);
      publish.disabled = !draft.slug || !window.showDirectoryPicker;
      status.textContent = !draft.slug
        ? uiText("입력하면 주소를 자동으로 만듭니다.", "The URL is generated as you type.")
        : key +
          "/" +
          filename() +
          " · " +
          (db ? uiText("자동 저장", "Autosave") : uiText("이 탭에서만 유지", "This tab only"));
      if (!online && !window.showDirectoryPicker)
        status.textContent += uiText(" · 이 브라우저에서는 내보내기를 사용하세요.", " · Use Export in this browser.");
    } catch (error) {
      publish.disabled = true;
      preview.textContent =
        source.hidden &&
        (key === "music" ||
          !draft.text.trim() ||
          !panel.querySelector(".headline")?.value ||
          (key === "gallery" && !draft.text.includes("images/")))
          ? {
              posts: uiText("글 제목을 입력하면 여기에 미리보기가 표시됩니다.", "Enter a title to preview the post."),
              gallery:
                uiText("앨범 제목과 사진을 추가하면 여기에 미리보기가 표시됩니다.", "Add a title and photos to preview the album."),
              music:
                uiText("제목과 곡 이름, YouTube 링크를 입력하면 여기에 미리보기가 표시됩니다.", "Add a title, track name and YouTube link to preview."),
            }[key]
          : String(error);
      status.textContent = db
        ? source.hidden
          ? uiText("브라우저 초안 자동 저장", "Draft autosaved in browser")
          : uiText("초안 자동 저장 · 원문을 확인하세요.", "Draft autosaved · Check source.")
        : uiText("자동 저장 불가", "Autosave unavailable");
    }
    download.disabled = !draft.text;
    if (save && !busy) notice.textContent = uiText("브라우저에서 편집 중", "Editing in browser");
    controls();
  }
  const panel = $("#compose"),
    format = $("#format");
  function generateSlug() {
    const prefix = { posts: "post", gallery: "album", music: "mix" }[kind];
    slug.value =
      prefix +
      "-" +
      today.replaceAll("-", "") +
      "-" +
      crypto.randomUUID().slice(0, 8);
  }
  function renderFields(raw = false) {
    if (!raw) {
      try {
        compose(panel, kind, source, {
          change: () => update(),
          photo: (path) => urls.get(path.slice(7)),
          locate: openPlaces,
          batch: applyCities,
          pick: () => $("#pick input").click(),
        });
      } catch {
        raw = true;
        status.textContent = uiText("원문 형식을 확인한 뒤 입력 양식으로 전환하세요.", "Check the source format before switching to the form.");
      }
    }
    panel.hidden = raw;
    source.hidden = !raw;
    format.textContent = raw ? uiText("입력 양식", "Form") : uiText("원문", "Source");
    $("#places").hidden = kind !== "gallery" || !raw;
    $("#pick").hidden = kind === "music" || (kind === "gallery" && !raw);
  }
  format.onclick = () => renderFields(source.hidden);
  $("#fresh").onclick = () => {
    const draft = drafts.get(kind);
    if (
      draft.text !== templates[kind] &&
      (draft.savedText !== draft.text || draft.savedSlug !== draft.slug) &&
      !confirm(
        uiText("저장하지 않은 브라우저 편집본을 지우고 새로 작성할까요? 서버에 저장한 내용은 유지됩니다.", "Discard unsaved browser edits and start over? Server copies will remain."),
      )
    )
      return;
    const fresh = { text: templates[kind], slug: "", files: {} };
    drafts.set(kind, fresh);
    persist(kind, fresh);
    load();
    panel.querySelector("input")?.focus();
  };
  async function applyCities(album) {
    const draft = drafts.get("gallery");
    const original = source.value;
    const files = new Map();
    for (const { file } of album.photos) {
      const data = draft.files[file.slice(7)];
      if (data && !album.places.has(file)) files.set(file, data);
    }
    if (!files.size) {
      notice.textContent = uiText("위치를 새로 지정할 사진이 없습니다.", "No photos need a new location.");
      return;
    }
    return task(async () => {
      notice.textContent = uiText("이 기기에서 GPS를 확인하고 있어요…", "Checking GPS on this device…");
      const { citySuggestions } = await import("/atlas/places.js");
      const places = await citySuggestions(files);
      if (
        !host.isConnected ||
        kind !== "gallery" ||
        drafts.get(kind) !== draft ||
        source.value !== original ||
        !source.hidden
      ) {
        notice.textContent = uiText("편집 내용이 바뀌었어요. 다시 시도하세요.", "Edits changed. Try again.");
        return;
      }
      if (!places.length) {
        notice.textContent =
          uiText("GPS가 있는 사진이 없습니다. 개별 위치 설정을 이용하세요.", "No photos with GPS data. Set locations individually.");
        return;
      }
      const names = [
        ...new Set(places.map((p) => p.label + " (" + p.country + ")")),
      ];
      if (
        !confirm(
          places.length +
            uiText("장의 공개 위치를 가까운 도시 중심으로 설정할까요?\n", " photos · Share the nearest city center?\n") +
            names.join(", ") +
            uiText("\n촬영 시각과 원래 좌표는 추가하지 않습니다. 발행 전 사진별로 바꿀 수 있어요.", "\nCapture times and original coordinates will be omitted. You can edit each photo before publishing."),
        )
      ) {
        notice.textContent = uiText("일괄 설정을 취소했습니다.", "Bulk update canceled.");
        return;
      }
      for (const place of places) album.places.set(place.file, place);
      const scroll = panel.scrollTop;
      source.value = serializeDraft(kind, album);
      update();
      renderFields();
      panel.scrollTop = scroll;
      notice.textContent =
        places.length + uiText("장에 지역을 적용했어요. 저장 후 발행해 주세요.", " photos updated. Save before publishing.");
    });
  }
  let closePlaces;
  $("#places").onclick = () => openPlaces();
  async function openPlaces(selected) {
    try {
      const { edit } = await import("/atlas/places.js");
      if (kind !== "gallery" || !host.isConnected) return;
      closePlaces?.();
      closePlaces = edit(
        surface,
        source,
        drafts.get(kind).files,
        () => {
          const scroll = panel.scrollTop;
          update();
          renderFields(!source.hidden);
          panel.scrollTop = scroll;
        },
        selected,
      );
    } catch (error) {
      status.textContent = error.message;
    }
  }
  function load() {
    closePlaces?.();
    for (const url of urls.values()) URL.revokeObjectURL(url);
    urls.clear();
    const draft = drafts.get(kind);
    source.value = draft.text;
    slug.value = draft.slug;
    source.hidden = true;
    $("#browse").hidden = !blobs || kind === "music";
    $("#media").close();
    release.close();
    update(false);
    renderFields();
    panel.scrollTop = 0;
    notice.textContent =
      draft.savedSlug === slug.value && draft.revision
        ? (online ? uiText("저장본 · 버전 ", "Saved · v") : uiText("비공개 초안 · 버전 ", "Private draft · v")) + draft.revision
        : uiText("비공개 초안", "Private draft");
  }
  source.disabled = false;

  slug.oninput = source.oninput = () => update();
  preview.onclick = (e) => e.preventDefault();
  load();
  function attach(files, existing) {
    if (kind === "music") return;
    const key = kind,
      draft = drafts.get(key);
    const body = source.hidden && key === "posts" ? $("#bodyText") : null;
    const target = body || source;
    let added = false;
    for (const file of files) {
      if (
        !(file.type === "image/png" || (blobs && file.type === "image/jpeg")) ||
        !file.size ||
        file.size > (blobs ? 32 : 8) * 1048576
      ) {
        status.textContent = blobs
          ? uiText("32MiB 이하 JPEG 또는 PNG만 추가할 수 있습니다.", "Choose a JPEG or PNG up to 32 MiB.")
          : uiText("8MB 이하 PNG만 추가할 수 있습니다.", "Choose a PNG up to 8 MB.");
        continue;
      }
      const id =
        existing ??
        crypto.randomUUID() + (file.type === "image/jpeg" ? ".jpg" : ".png");
      const name = file.name
        .replace(/\.[^.]+$/, "")
        .replace(/[|\[\]\n\r]/g, " ");
      if (
        key === "gallery" &&
        existing &&
        source.value
          .split("\n")
          .some((line) => line.split("|")[0].trim() === "images/" + id)
      ) {
        status.textContent = uiText("이미 앨범에 있는 사진입니다.", "Already in this album.");
        continue;
      }
      draft.files[id] = file;
      added = true;
      const text =
        key === "gallery"
          ? "\nimages/" + id + " | " + name + " | \n"
          : "\n\n![" + name + "](../images/" + id + ")\n\n";
      const pos =
        key === "gallery" || (!body && target.selectionStart === 0)
          ? target.value.length
          : target.selectionStart;
      target.setRangeText(text, pos, pos, "end");
    }
    if (!added) return;
    if (body) body.oninput();
    else update();
    if (source.hidden && key === "gallery") {
      renderFields();
      panel.scrollTop = panel.scrollHeight;
    }
  }
  const media = $("#media"),
    collection = $("#collection"),
    display = $("#display"),
    insert = $("#insert"),
    detail = $("#detail");
  if (blobs) $("#pick input").accept = "image/png,image/jpeg";
  $("#local").onclick = () => {
    media.close();
    $("#pick input").click();
  };
  $("#dismiss").onclick = () => media.close();
  let selected,
    previewFile,
    previewUrl,
    pendingPhoto,
    generation = 0;
  function releasePhoto() {
    pendingPhoto?.abort();
    if (previewUrl) URL.revokeObjectURL(previewUrl);
    previewUrl = previewFile = pendingPhoto = null;
  }
  media.onclose = () => {
    releasePhoto();
    generation++;
    display.replaceChildren();
    selected = null;
  };
  async function listPhotos(before = "") {
    const version = generation;
    const entries = await api(
      before ? "?before=" + before : "",
      undefined,
      "media",
    );
    if (version !== generation || !media.open) return;
    if (!entries.length && !before)
      display.textContent = uiText("저장된 사진이 없습니다.", "No saved photos.");
    for (const item of entries) {
      const button = document.createElement("button");
      button.textContent = item.label || item.name;
      const info = document.createElement("small");
      info.textContent =
        (item.mime === "image/jpeg" ? "JPEG" : "PNG") +
        " · " +
        (item.size / 1048576).toFixed(2) +
        " MiB";
      button.append(info);
      button.onclick = async () => {
        releasePhoto();
        collection
          .querySelector("[aria-pressed=true]")
          ?.setAttribute("aria-pressed", "false");
        button.setAttribute("aria-pressed", "true");
        insert.disabled = true;
        selected = item;
        const image = new Image();
        image.alt = item.label;
        image.onload = () => {
          if (selected === item) {
            insert.disabled = false;
            detail.textContent =
              image.naturalWidth +
              " × " +
              image.naturalHeight +
              " · " +
              info.textContent;
          }
        };
        image.onerror = () => {
          if (selected === item)
            display.textContent = uiText("사진을 불러오지 못했습니다.", "Could not load photo.");
        };
        detail.textContent = uiText("불러오는 중…", "Loading…");
        display.textContent = "";
        pendingPhoto = new AbortController();
        try {
          const file = await original(
            item.name,
            item.label,
            pendingPhoto.signal,
          );
          if (selected !== item || !media.open) return;
          previewFile = file;
          previewUrl = URL.createObjectURL(file);
          image.src = previewUrl;
          display.replaceChildren(image);
        } catch (error) {
          if (error.name !== "AbortError" && selected === item)
            detail.textContent = error.message;
        }
      };
      collection.append(button);
      if (!selected) button.click();
    }
    if (entries.length === 24) {
      const more = document.createElement("button");
      more.textContent = uiText("더 보기", "More");
      more.onclick = () => {
        more.remove();
        listPhotos(entries.at(-1).cursor).catch(
          (e) => (detail.textContent = e.message),
        );
      };
      collection.append(more);
    }
  }
  $("#browse").onclick = () => {
    generation++;
    selected = null;
    insert.disabled = true;
    collection.replaceChildren();
    display.textContent = uiText("사진을 불러오는 중…", "Loading photos…");
    detail.textContent = uiText("JPEG · PNG / 최대 32MiB", "JPEG · PNG / up to 32 MiB");
    media.showModal();
    listPhotos().catch((e) => (display.textContent = e.message));
  };
  insert.onclick = () => {
    if (!selected || !previewFile) return;
    attach([previewFile], selected.name);
    media.close();
  };
  async function original(name, label = name, signal) {
    const res = await fetch("/studio/media/" + name, { signal });
    if (!res.ok) throw Error(uiText("원본 사진을 불러오지 못했습니다.", "Could not load original."));
    const blob = await res.blob();
    return new File([blob], label, { type: blob.type });
  }
  async function upload(name, file) {
    const metadata = JSON.stringify({
      name,
      label: file.name.slice(0, 240),
      size: file.size,
    });
    const options = {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: metadata,
    };
    const result = await api("/prepare", options, "media");
    if (result.ready) return;
    const put = await fetch(result.url, {
      method: "PUT",
      credentials: "omit",
      body: file,
    });
    if (!put.ok) throw Error(uiText("사진 업로드 실패 · 다시 저장하세요.", "Upload failed · Save again."));
    await api("/finish", options, "media");
  }
  $("#pick input").onchange = (e) => {
    attach(e.target.files);
    e.target.value = "";
  };
  host.ondragover = (e) => e.preventDefault();
  host.ondrop = (e) => {
    e.preventDefault();
    attach(e.dataTransfer.files);
  };
  function exportFile(name, blob) {
    const a = document.createElement("a");
    a.download = name;
    a.href = URL.createObjectURL(blob);
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 2000);
  }
  download.onclick = () => {
    const draft = drafts.get(kind);
    exportFile(
      (draft.slug || "draft") + extensions[kind],
      new Blob([draft.text], { type: "text/plain" }),
    );
    for (const [name, file] of Object.entries(draft.files))
      exportFile(name, file);
  };
  async function checkNew(dir, name) {
    try {
      await dir.getFileHandle(name);
      throw Error(uiText("기존 파일을 보호하려면 새 이름을 선택하세요.", "Choose a new filename to protect existing files."));
    } catch (e) {
      if (e.name !== "NotFoundError") throw e;
    }
  }
  async function writeNew(dir, name, blob) {
    await checkNew(dir, name);
    const file = await dir.getFileHandle(name, { create: true });
    const stream = await file.createWritable();
    await stream.write(blob);
    await stream.close();
  }
  publish.onclick = async () => {
    if (!slug.value) return;
    const key = kind,
      name = filename(),
      { text, files } = structuredClone(drafts.get(key));
    publish.disabled = true;
    try {
      draft_preview(key, slug.value, text);
      const root = await window.showDirectoryPicker({ mode: "readwrite" });
      if (root.name !== "content")
        throw Error(uiText("갈피 프로젝트의 content 폴더를 선택하세요.", "Select the Galpi project’s content folder."));
      const target = await root.getDirectoryHandle(key);
      await checkNew(target, name);
      if (
        !confirm(
          "content/" +
            key +
            "/" +
            name +
            uiText(" 파일을 추가합니다. 로컬 사이트 방문자에게 공개됩니다.", " will be added and visible to local site visitors."),
        )
      )
        return;
      if (Object.keys(files).length) {
        const images = await root.getDirectoryHandle("images", {
          create: true,
        });
        for (const [id, file] of Object.entries(files)) {
          if (!/^[a-f0-9-]{36}\.(png|jpg)$/.test(id))
            throw Error(uiText("사진 이름을 확인하세요.", "Check the photo name."));
          await writeNew(images, id, file);
        }
      }
      await writeNew(target, name, text);
      status.textContent = name + uiText(" 발행 완료 · 데스크톱을 새로고침하세요.", " published · Refresh the desktop.");
    } catch (e) {
      status.textContent = e.name === "AbortError" ? uiText("발행 취소", "Unpublish") : e.message;
    } finally {
      publish.disabled = false;
    }
  };

  async function api(path = "", options, resource = "drafts") {
    const response = await fetch("/studio/" + resource + path, options);
    if (response.status === 401) {
      signOut();
      throw Error(uiText("다시 로그인하세요.", "Sign in again."));
    }
    if (response.status === 409 && resource === "manage")
      throw Error(uiText("상태가 변경됐습니다. 새로고침 후 다시 시도하세요.", "Status changed. Refresh and try again."));
    if (response.status === 409 && resource === "publication")
      throw Error(
        uiText("서버 버전 또는 공개 상태가 바뀌었거나 같은 주소의 파일이 있습니다. 최신 저장본을 확인하세요.", "Server state changed or this URL is in use. Check the latest version."),
      );
    if (response.status === 409)
      throw Error(
        uiText("다른 버전이 있습니다. 새 이름으로 저장하거나 다시 불러오세요.", "Another version exists. Save under a new name or reload."),
      );
    if (response.status === 422)
      throw Error(uiText("발행할 수 없습니다. 제목과 형식, 첨부 사진을 확인하세요.", "Cannot publish. Check the title, format and attached photos."));
    if (response.status === 413)
      throw Error(uiText("원문 또는 첨부 용량이 너무 큽니다.", "Source or attachments too large."));
    if (response.status === 503)
      throw Error(uiText("저장소에 연결할 수 없습니다. 잠시 후 다시 시도하세요.", "Storage unavailable. Try again later."));
    if (!response.ok)
      throw Error(uiText("초안을 처리하지 못했습니다. 원문과 사진을 확인하세요.", "Cannot process draft. Check the source and photos."));
    return response.json();
  }

  async function refresh(selected = "") {
    if (online) return;
    const entries = await api();
    library.replaceChildren(
      new Option(
        entries.length ? storage + uiText(" 초안 선택", " · Select draft") : storage + uiText(" · 초안 없음", " · No drafts"),
        "",
      ),
    );
    for (const { kind: key, slug: name, revision, published } of entries) {
      const label = { posts: uiText("개발 노트", "Dev Notes"), gallery: uiText("사진 앨범", "Photo albums"), music: uiText("음악", "Music") }[
        key
      ];
      library.add(
        new Option(
          label +
            " · " +
            name +
            " · v" +
            revision +
            (online ? (published ? uiText(" · 공개 v", " · Public v") + published : uiText(" · 비공개", " · Private")) : ""),
          key + "/" + name,
        ),
      );
    }
    library.value = selected;
    controls();
  }

  $("#done").onclick = () => release.close();
  manage.onclick = async () => {
    const draft = drafts.get(kind);
    if (draft.savedText !== source.value || draft.savedSlug !== slug.value) {
      await saveDraft();
      if (
        drafts.get(kind) !== draft ||
        draft.savedText !== source.value ||
        draft.savedSlug !== slug.value
      )
        return;
    }
    return task(async () => {
      const name = slug.value,
        key = kind;
      const local = drafts.get(key);
      if (!name || local.savedSlug !== name || !local.revision)
        throw Error(uiText("먼저 저장하거나 서버 초안을 불러오세요.", "Save or load a server draft first."));
      const path = key + "/" + name;
      const draft = await api("/" + path);
      if (!host.isConnected || kind !== key || name !== slug.value) return;
      const { revision, published, scheduled, due } = draft;
      const current =
        revision === local.revision && draft.text === source.value;
      const address = $("#address");
      address.textContent = "/" + path + "/";
      if (published) address.href = address.textContent;
      else address.removeAttribute("href");
      $("#visibility").textContent = published
        ? uiText("공개 중 · v", "Public · v") + published
        : uiText("비공개", "Private");
      $("#explain").textContent = !current
        ? uiText("편집본과 서버 버전이 다릅니다. 발행하려면 먼저 저장하거나 다시 불러오세요.", "Edits differ from the server version. Save or reload before publishing.")
        : published === revision
          ? uiText("최신 저장본이 공개 중입니다. 비공개로 바꿔도 저장본은 남습니다.", "Latest version is public. Making it private keeps the saved copy.")
          : uiText("저장한 v", "Saved v") +
            revision +
            uiText("의 원문과 첨부 사진이 방문자에게 공개됩니다. 공개한 내용을 다른 사람이 저장할 수 있습니다.", " and attached photos will be public. Others can save a copy.");
      if (key === "gallery" && current) {
        const rows = draft.text
          .split("\n")
          .slice(2)
          .map((row) => row.trim())
          .filter((row) => row.startsWith("place:"));
        if (rows.length) {
          const exact = rows.filter((row) =>
            /"mode"\s*:\s*"exact"/.test(row),
          ).length;
          $("#explain").textContent +=
            uiText(" 위치 공개 ", " Locations shared · ") +
            rows.length +
            uiText("장 중 정확한 좌표 ", " photos, exact coordinates · ") +
            exact +
            uiText("장. 입력한 촬영 시각과 장소 이름도 공개됩니다.", " photos. Capture times and place names will also be public.");
        }
      }
      if (scheduled) {
        $("#visibility").textContent +=
          " · v" + scheduled + uiText(" 예약 ", " scheduled for ") + new Date(due).toLocaleString(uiText("ko-KR", "en-US"));
        $("#explain").textContent +=
          uiText(" 예약 변경 또는 즉시 발행 시 기존 예약은 취소됩니다.", " Rescheduling or publishing now cancels the existing schedule.");
      }
      $("#scheduleRow").hidden = !current || published === revision;
      $("#when").value = "";
      makePrivate.hidden = !published;
      makePublic.hidden = !current || published === revision;
      makePublic.textContent = "v" + revision + uiText(" 발행", " publish");
      function change(visible, at = null) {
        if (at !== null && (!Number.isFinite(at) || at <= Date.now())) {
          $("#explain").textContent = uiText("현재보다 늦은 날짜와 시각을 선택하세요.", "Select a future date and time.");
          return;
        }
        return task(async () => {
          $("#schedule").disabled =
            makePublic.disabled =
            makePrivate.disabled =
            $("#done").disabled =
              true;
          $("#explain").textContent = visible
            ? uiText("공개본을 만드는 중…", "Publishing…")
            : uiText("비공개로 전환 중…", "Making private…");
          try {
            const result = await api(
              "",
              {
                method: "POST",
                headers: { "Content-Type": "application/json" },
                body: JSON.stringify({
                  kind: key,
                  slug: name,
                  revision,
                  published,
                  scheduled,
                  due,
                  at,
                  visible,
                }),
              },
              "publication",
            );
            release.close();
            const message = result.scheduled
              ? uiText("예약 완료 · ", "Scheduled · ") + new Date(at).toLocaleString(uiText("ko-KR", "en-US"))
              : result.published
                ? uiText("발행 완료 · v", "Published · v") + result.published
                : uiText("비공개 전환 완료", "Now private");
            notice.textContent = message;
            try {
              await refresh(path);
            } catch {
              notice.textContent = message + uiText(" · 목록 새로고침 필요", " · Refresh list");
            }
          } catch (error) {
            $("#explain").textContent = error.message;
            notice.textContent = error.message;
          } finally {
            $("#schedule").disabled =
              makePublic.disabled =
              makePrivate.disabled =
              $("#done").disabled =
                false;
          }
        });
      }
      $("#schedule").onclick = () =>
        change(true, new Date($("#when").value).getTime());
      makePublic.onclick = () => change(true);
      makePrivate.onclick = () => change(false);
      release.showModal();
    });
  };
  function encode(file) {
    return new Promise((resolve, reject) => {
      const reader = new FileReader();
      reader.onload = () => resolve(reader.result.split(",")[1]);
      reader.onerror = () => reject(reader.error);
      reader.readAsDataURL(file);
    });
  }
  async function task(work) {
    if (busy) return;
    busy = true;
    controls();
    try {
      await work();
    } catch (error) {
      notice.textContent = error.message;
    } finally {
      busy = false;
      controls();
    }
  }
  function saveDraft() {
    return task(async () => {
      if (!slug.value && !drafts.get(kind).savedSlug) {
        generateSlug();
        update();
      }
      if (!/^[a-z0-9-]{1,72}$/.test(slug.value))
        throw Error(uiText("파일 이름을 영문 소문자, 숫자, 하이픈으로 입력하세요.", "Use lowercase letters, numbers and hyphens for the filename."));
      if (!source.value.trim()) throw Error(uiText("원문을 입력하세요.", "Enter source text."));
      const key = kind,
        draft = drafts.get(key);
      const { slug: name, text, files } = structuredClone(draft);
      const revision = draft.savedSlug === name ? draft.revision : 0;
      if (
        !blobs &&
        Object.values(files).reduce((sum, f) => sum + f.size, 0) >
          16 * 1024 * 1024
      )
        throw Error(uiText("첨부 사진 합계는 16MB까지 저장할 수 있습니다.", "Attached photos must total 16 MB or less."));
      notice.textContent = uiText("서버에 저장 중…", "Saving to server…");
      const images = {};
      for (const [id, file] of Object.entries(files)) {
        if (blobs) {
          notice.textContent =
            uiText("사진 저장 중 · ", "Saving photos · ") +
            (Object.keys(images).length + 1) +
            " / " +
            Object.keys(files).length;
          await upload(id, file);
          images[id] = true;
        } else images[id] = await encode(file);
      }
      const body = JSON.stringify({
        kind: key,
        slug: name,
        text,
        revision,
        files: images,
      });
      if (storage === "Neon" && new Blob([body]).size > 4000000)
        throw Error(
          uiText("Neon 초안은 인코딩된 사진과 원문을 합쳐 4MB까지 저장할 수 있습니다.", "Neon drafts allow up to 4 MB including encoded photos and text."),
        );
      const saved = await api("", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body,
      });
      if (!host.isConnected) return;
      draft.savedSlug = name;
      draft.savedText = text;
      if (kind === key && draft.text === text) manage.textContent = uiText("발행 관리", "Publishing");
      draft.revision = saved.revision;
      persist(key, draft);
      const label = storage + uiText(" 비공개 저장 완료 · v", " saved privately · v") + saved.revision;
      try {
        await refresh(key + "/" + name);
      } catch {
        notice.textContent = label + uiText(" · 목록 새로고침 필요", " · Refresh list");
        return;
      }
      notice.textContent =
        draft.text === text && draft.slug === name
          ? label
          : label + uiText(" · 이후 변경 있음", " · New changes");
    });
  }

  openDraft.onclick = () => openEntry(library.value);
  function openEntry(path) {
    return task(async () => {
      notice.textContent = uiText("불러오는 중…", "Loading…");
      const d = await api("/" + path);
      const files = {};
      for (const [name, data] of Object.entries(d.files)) {
        if (data === true) {
          files[name] = await original(name);
          continue;
        }
        const bytes = Uint8Array.from(atob(data), (c) => c.charCodeAt(0));
        files[name] = new File([bytes], name, { type: "image/png" });
      }
      if (
        !host.isConnected ||
        !confirm(
          uiText("이 종류의 브라우저 작업본을 ", "Replace browser edits with the ") + d.slug + uiText(" 초안으로 교체할까요?", " draft?"),
        )
      ) {
        notice.textContent = uiText("불러오기 취소", "Load canceled");
        return;
      }
      for (const url of urls.values()) URL.revokeObjectURL(url);
      urls.clear();
      const draft = {
        text: d.text,
        slug: d.slug,
        savedSlug: d.slug,
        savedText: d.text,
        revision: d.revision,
        files,
      };
      drafts.set(d.kind, draft);
      persist(d.kind, draft);
      kind = d.kind;
      select(kinds.indexOf(kind));
      load();
    });
  }
  if (online)
    setupCatalog($, api, openEntry, () => kind + "/" + slug.value, notice);
  else task(() => refresh());
  async function logout() {
    try {
      const result = await fetch("/studio/logout", { method: "POST" });
      if (!result.ok) throw Error();
      signOut(true);
    } catch {
      notice.textContent = uiText("로그아웃 실패 · 연결을 확인하세요.", "Sign out failed · Check your connection.");
    }
  }
  return {
    render(index, mode, command) {
      if (kind !== kinds[index]) {
        kind = kinds[index];
        load();
      }
      if (host.getAttribute("mode") !== String(mode))
        host.setAttribute("mode", mode);
      if (command === 1) saveDraft();
      if (command === 2) logout();
    },
    destroy() {
      releasePhoto();
      closePlaces?.();
      db?.close();
      for (const url of urls.values()) URL.revokeObjectURL(url);
    },
  };
}

function setupCatalog($, api, openEntry, editing, notice) {
  const modal = $("#catalog"),
    items = $("#items"),
    panel = $("#inspector"),
    versions = $("#versions"),
    result = $("#comparison"),
    status = $("#catalogStatus");
  const filters = [
    $("#findEntry"),
    $("#entryType"),
    $("#entryStatus"),
    $("#entrySort"),
  ];
  const labels = { posts: uiText("개발 노트", "Dev Notes"), gallery: uiText("사진 앨범", "Photo albums"), music: uiText("음악", "Music") };
  const key = (row) => row.kind + "/" + row.slug;
  const date = (ms) =>
    new Date(ms).toLocaleString(uiText("ko-KR", "en-US"), {
      dateStyle: "short",
      timeStyle: "short",
    });
  const state = (row) =>
    row.trashed
      ? uiText("휴지통", "Trash")
      : row.scheduled
        ? uiText("예약", "Scheduled")
        : row.published
          ? row.published === row.revision
            ? uiText("공개", "Public")
            : uiText("공개 · 수정 중", "Public · Editing")
          : uiText("비공개", "Private");
  const error = (e) => (status.textContent = e.message);
  let entries = [],
    active = null,
    epoch = 0,
    request = 0;
  async function inspect(row) {
    const id = ++epoch;
    active = row;
    for (const item of items.children)
      item.setAttribute("aria-pressed", String(item.value === key(row)));
    panel.hidden = false;
    panel.scrollTop = 0;
    $("#entryTitle").textContent = row.title || row.slug;
    $("#entryInfo").textContent =
      labels[row.kind] +
      " · " +
      key(row) +
      " · " +
      state(row) +
      (row.published ? " v" + row.published : "") +
      (row.scheduled ? " · v" + row.scheduled + uiText(" 발행 ", " published ") + date(row.due) : "");
    $("#recover").hidden = !row.trashed;
    $("#editEntry").hidden = $("#trashEntry").hidden = row.trashed;
    $("#cancelSchedule").hidden = !row.scheduled;
    const restore = $("#restoreVersion");
    restore.hidden = true;
    versions.disabled = true;
    versions.replaceChildren();
    result.textContent = uiText("수정 이력을 읽는 중…", "Loading history…");
    $("#baseline").textContent = "";
    const path = "/" + key(row);
    const history = await api(path, undefined, "history");
    if (id !== epoch) return;
    if (history[0].revision !== row.revision)
      throw Error(uiText("새 버전이 있습니다. 새로고침해 주세요.", "New version available. Refresh."));
    for (const version of history)
      versions.add(
        new Option(
          "v" +
            version.revision +
            " · " +
            date(version.updated) +
            uiText(" · 사진 ", " · Photos ") +
            version.photos,
          version.revision,
        ),
      );
    versions.selectedIndex = history.length > 1 ? 1 : 0;
    const current = await api(path + "/" + row.revision, undefined, "history");
    if (id !== epoch) return;
    async function compare() {
      const previous = Number(versions.value);
      restore.hidden = true;
      result.textContent = uiText("비교 중…", "Comparing…");
      const earlier =
        previous === row.revision
          ? current
          : await api(path + "/" + previous, undefined, "history");
      if (id !== epoch || Number(versions.value) !== previous) return;
      const same = previous === row.revision;
      $("#baseline").textContent = same
        ? uiText("최신 저장본 · v", "Latest · v") + previous
        : "v" + previous + " → v" + row.revision + uiText(" (최신)　− 삭제　+ 추가", " (latest)　− Removed　+ Added");
      if (same) result.textContent = current.text;
      else if (wasm.revision_diff)
        result.innerHTML = wasm.revision_diff(earlier.text, current.text);
      else
        result.textContent = uiText("비교 기능을 사용하려면 페이지를 새로고침하세요.", "Refresh to compare versions.");
      result.scrollTop = 0;
      restore.hidden = same || row.trashed;
    }
    versions.onchange = () => compare().catch(error);
    versions.disabled = false;
    await compare();
  }
  function draw(preferred) {
    ++epoch;
    const [query, kind, mode, sort] = filters.map((f) => f.value.trim());
    const rows = entries.filter((row) => {
      if (row.trashed !== (mode === "trash") || (kind && row.kind !== kind))
        return false;
      if (
        (mode === "scheduled" && !row.scheduled) ||
        (mode === "public" && !row.published) ||
        (mode === "private" && row.published) ||
        (mode === "editing" &&
          row.revision <= Math.max(row.scheduled || 0, row.published || 0))
      )
        return false;
      return (row.title + " " + row.slug)
        .toLowerCase()
        .includes(query.toLowerCase());
    });
    if (sort === "oldest") rows.reverse();
    if (sort === "title")
      rows.sort((a, b) =>
        (a.title || a.slug).localeCompare(b.title || b.slug, "ko"),
      );
    items.replaceChildren();
    active = null;
    panel.hidden = true;
    status.textContent = rows.length + uiText("개 항목", " items");
    if (!rows.length) {
      const message = document.createElement("p");
      message.className = "empty";
      message.textContent = entries.length
        ? uiText("조건에 맞는 항목이 없습니다.", "No results.")
        : uiText("저장된 콘텐츠가 없습니다.", "No saved content.");
      items.append(message);
      status.textContent = entries.length
        ? uiText("검색어나 필터를 변경해 보세요.", "Try another search or filter.")
        : uiText("편집기에서 첫 초안을 저장하면 여기에 표시됩니다.", "Save your first draft in the editor to see it here.");
      return;
    }
    for (const row of rows) {
      const button = document.createElement("button");
      button.value = key(row);
      const badge = document.createElement("em"),
        type = document.createElement("small"),
        title = document.createElement("b"),
        meta = document.createElement("small");
      badge.textContent = state(row);
      type.textContent = labels[row.kind];
      title.textContent = row.title || row.slug;
      meta.textContent = "v" + row.revision + " · " + date(row.updated);
      button.append(badge, type, title, meta);
      button.onclick = () => inspect(row).catch(error);
      items.append(button);
    }
    const selected = rows.find((r) => key(r) === preferred) ?? rows[0];
    items.children[rows.indexOf(selected)].scrollIntoView({ block: "nearest" });
    inspect(selected).catch(error);
  }
  async function reload(preferred, message) {
    const version = ++request;
    status.textContent = uiText("콘텐츠를 불러오는 중…", "Loading content…");
    const rows = await api("", undefined, "catalog");
    if (version !== request || !modal.open) return;
    entries = rows;
    draw(preferred);
    if (message) status.textContent = message;
  }
  for (const field of filters)
    field.oninput = () => draw(active && key(active));
  $("#libraryButton").onclick = () => {
    filters.forEach((f) =>
      f.tagName === "SELECT" ? (f.selectedIndex = 0) : (f.value = ""),
    );
    modal.showModal();
    reload(editing()).catch(error);
  };
  modal.onclose = () => {
    ++request;
    ++epoch;
    items.replaceChildren();
    result.replaceChildren();
    entries = [];
    active = null;
    panel.hidden = true;
  };
  $("#exitCatalog").onclick = () => modal.close();
  $("#sync").onclick = () => reload(active && key(active)).catch(error);
  $("#editEntry").onclick = () => {
    const path = key(active);
    modal.close();
    openEntry(path);
  };
  async function change(action, description, message) {
    const row = active;
    const target = Number(versions.value);
    if (!row || !confirm((row.title || row.slug) + "\n" + description)) return;
    const { kind, slug, revision, published, scheduled, due } = row;
    modal.inert = true;
    try {
      const data = await api(
        "",
        {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({
            action,
            kind,
            slug,
            revision,
            published,
            scheduled,
            due,
            target,
          }),
        },
        "manage",
      );
      if (action === "restoreVersion")
        message =
          "v" + data.revision + uiText("으로 복원했습니다. 편집기로 열어 확인하세요.", " restored. Open in the editor to review.");
      if (editing() === key(row)) notice.textContent = message;
      await reload(key(row), message);
    } catch (e) {
      error(e);
    } finally {
      modal.inert = false;
    }
  }
  $("#trashEntry").onclick = () =>
    change(
      "trash",
      uiText("공개와 예약을 해제하고 휴지통으로 옮길까요?", "Unpublish, cancel schedules and move to trash?"),
      uiText("휴지통으로 옮겼습니다.", "Moved to trash."),
    );
  $("#recover").onclick = () =>
    change("recover", uiText("비공개 상태로 복구할까요?", "Restore as private?"), uiText("비공개로 복구했습니다.", "Restored as private."));
  $("#cancelSchedule").onclick = () =>
    change(
      "cancel",
      uiText("예약을 취소할까요? 기존 공개본은 유지됩니다.", "Cancel schedule? Published content will remain."),
      uiText("발행 예약을 취소했습니다.", "Schedule canceled."),
    );
  $("#restoreVersion").onclick = () =>
    change(
      "restoreVersion",
      "v" +
        versions.value +
        uiText("의 원문과 사진을 새 버전으로 복원할까요? 기존 공개본과 예약은 유지됩니다.", " · Restore source and photos as a new version? Published content and schedules will remain."),
    );
}
