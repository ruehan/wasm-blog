const uiText = (ko, en) => globalThis.document?.documentElement?.lang === "en" ? en : ko;
// The existing draft source is the single saved representation. Unsupported
// documents stay in source mode until they can be edited without losing data.
export function parseDraft(kind, source) {
  if (kind === "music") {
    const mix = JSON.parse(source);
    if (
      typeof mix.title !== "string" ||
      !Array.isArray(mix.blocks) ||
      mix.blocks.some(
        (b) =>
          !b ||
          typeof b.text !== "string" ||
          (b.youtube != null && typeof b.youtube !== "string"),
      )
    )
      throw Error();
    return mix;
  }
  const lines = source.replaceAll("\r\n", "\n").split("\n");
  if (kind === "gallery") {
    const [title = "", description = "", ...rows] = lines;
    const photos = [],
      places = new Map();
    let date = "";
    for (const row of rows) {
      if (!row.trim()) continue;
      if (row.startsWith("date:") && !date) {
        date = row.slice(5).trim();
        continue;
      }
      if (row.startsWith("place:")) {
        const place = JSON.parse(row.slice(6));
        if (places.has(place.file)) throw Error();
        places.set(place.file, place);
        continue;
      }
      const [file, name = "", ...caption] = row.split("|");
      if (!/^(images\/|gallery\/|@)/.test(file.trim())) throw Error();
      photos.push({
        file: file.trim(),
        name: name.trim(),
        caption: caption.join("|").trim(),
      });
    }
    for (const file of places.keys())
      if (!photos.some((p) => p.file === file)) throw Error();
    return { title, description, date, photos, places };
  }
  const end = lines[0] === "---" ? lines.indexOf("---", 1) : -1;
  const metadata = end > 0 ? lines.slice(1, end) : [];
  const start = end > 0 ? end + 1 : 0;
  const heading = lines.findIndex(
    (line, i) => i >= start && line.startsWith("# "),
  );
  if (heading < 0 || lines.slice(start, heading).some((s) => s.trim()))
    throw Error();
  const value = (key) =>
    metadata
      .find((row) => row.startsWith(key + ":"))
      ?.slice(key.length + 1)
      .trim() || "";
  return {
    title: lines[heading].slice(2),
    date: value("date"),
    tag: value("tag"),
    metadata,
    body: lines
      .slice(heading + 1)
      .join("\n")
      .replace(/^\n/, ""),
  };
}

export function serializeDraft(kind, d) {
  if (kind === "music") return JSON.stringify(d, null, 2);
  if (kind === "gallery") {
    const files = new Set(d.photos.map((p) => p.file));
    return [
      d.title,
      d.description,
      ...(d.date ? ["date: " + d.date] : []),
      ...d.photos.map(
        (p) =>
          p.file + " | " + p.name.replaceAll("|", "｜") + " | " + p.caption,
      ),
      ...[...d.places.values()]
        .filter((p) => files.has(p.file))
        .map((p) => "place: " + JSON.stringify(p)),
    ].join("\n");
  }
  const fields = [...d.metadata];
  for (const key of ["date", "tag"]) {
    const i = fields.findIndex((line) => line.startsWith(key + ":"));
    if (i >= 0) fields.splice(i, 1);
    if (d[key]) fields.push(key + ": " + d[key]);
  }
  return [
    ...(fields.length ? ["---", ...fields, "---"] : []),
    "# " + d.title,
    "",
    d.body,
  ].join("\n");
}

function node(parent, tag, cls, text) {
  const el = document.createElement(tag);
  el.className = cls;
  if (text) el.textContent = text;
  parent.append(el);
  return el;
}
function button(parent, text, action, label = text) {
  const b = node(parent, "button", "", text);
  b.type = "button";
  b.onclick = action;
  b.title = label;
  b.setAttribute("aria-label", label);
  return b;
}
export function compose(
  root,
  kind,
  source,
  { change, photo, locate, pick, batch },
) {
  const d = parseDraft(kind, source.value);
  const commit = () => {
    source.value = serializeDraft(kind, d);
    change();
  };
  const field = (parent, name, obj, key, placeholder = "", type = "text") => {
    const wrap = node(parent, "label", "field", name);
    const input = node(wrap, type === "area" ? "textarea" : "input", "");
    if (type !== "area") input.type = type;
    input.placeholder = placeholder;
    input.value = obj[key] ?? "";
    input.setAttribute("aria-label", name);
    input.oninput = () => {
      obj[key] = input.value;
      commit();
    };
    return input;
  };
  root.replaceChildren();
  const title = field(
    root,
    { posts: uiText("글 제목", "Post title"), gallery: uiText("앨범 제목", "Album title"), music: uiText("큐레이션 제목", "Curation title") }[kind],
    d,
    "title",
    uiText("제목을 입력하세요", "Enter a title"),
  );
  title.className = "headline";
  const meta = node(root, "div", "metaFields");
  field(
    meta,
    uiText("날짜", "Date"),
    d,
    "date",
    "",
    d.date && !/^\d{4}-\d{2}-\d{2}$/.test(d.date) ? "text" : "date",
  );
  if (kind === "posts") {
    field(meta, uiText("분류", "Category"), d, "tag", uiText("예시 · Rust", "Example · Rust"));
    const body = field(
      root,
      uiText("본문", "Body"),
      d,
      "body",
      uiText("Markdown으로 작성하세요", "Write in Markdown"),
      "area",
    );
    body.id = "bodyText";
    return;
  }
  const gallery = kind === "gallery";
  if (gallery)
    field(
      root,
      uiText("앨범 소개", "Album description"),
      d,
      "description",
      uiText("여행이나 일상을 한 줄로 소개하세요", "Describe the trip or moment"),
    );
  const tools = node(root, "div", "composeTools");
  const rows = node(root, "div", "entries");
  const items = gallery ? d.photos : d.blocks;
  function draw(focus) {
    rows.replaceChildren();
    tools.replaceChildren();
    node(tools, "b", "", gallery ? uiText("사진 ", "Photo ") + items.length + uiText("장", " photos") : uiText("곡과 글", "Tracks and text"));
    if (gallery) {
      if (items.length > 1) button(tools, uiText("지역 일괄 설정", "Set locations"), () => batch(d));
      button(tools, uiText("＋ 사진 추가", "＋ Add photos"), pick);
      if (!items.length)
        node(
          rows,
          "div",
          "dropNote",
          uiText("사진을 여러 장 선택하거나 여기로 끌어오세요.", "Select multiple photos or drop them here."),
        );
    } else {
      const add = (item) => {
        items.push(item);
        commit();
        draw(items.length - 1);
      };
      button(tools, uiText("＋ 곡", "＋ Track"), () => add({ text: "", youtube: "" }));
      button(tools, uiText("＋ 글", "＋ Text"), () => add({ text: "" }));
    }
    items.forEach((item, i) => {
      const row = node(rows, "div", "entry");
      const bar = node(row, "div", "entryBar");
      const song = item.youtube != null;
      node(
        bar,
        "b",
        "",
        gallery
          ? i === 0
            ? uiText("표지", "Cover")
            : uiText("사진 ", "Photo ") + (i + 1)
          : (song ? uiText("곡 ", "Track ") : uiText("글 ", "Text ")) + (i + 1),
      );
      if (gallery) {
        const saved = d.places.get(item.file);
        const place = button(
          bar,
          saved?.mode === "city"
            ? uiText("지역 공개", "City shared")
            : saved
              ? uiText("위치 공개", "Location shared")
              : uiText("위치 설정", "Location"),
          () => locate(item.file),
        );
        place.disabled = !photo(item.file);
      }
      function move(to) {
        items.splice(to, 0, ...items.splice(i, 1));
        commit();
        draw(to);
      }
      button(bar, "↑", () => move(i - 1), uiText("위로 이동", "Move up")).disabled = i === 0;
      button(bar, "↓", () => move(i + 1), uiText("아래로 이동", "Move down")).disabled =
        i === items.length - 1;
      button(bar, uiText("삭제", "Delete"), () => {
        if (!confirm(uiText("이 항목을 편집본에서 뺄까요?", "Remove this item from your draft?"))) return;
        items.splice(i, 1);
        if (gallery && !items.some((p) => p.file === item.file))
          d.places.delete(item.file);
        commit();
        draw();
      });
      if (gallery) {
        const content = node(row, "div", "photoFields");
        const url = photo(item.file);
        if (url) {
          const image = node(content, "img", "");
          image.src = url;
          image.alt = item.name;
          image.loading = "lazy";
        }
        const group = node(content, "div", "photoCopy");
        field(group, uiText("사진 제목", "Photo title"), item, "name", uiText("제목", "Title"));
        field(group, uiText("사진 설명", "Photo description"), item, "caption", uiText("설명 추가", "Add a description"));
      } else if (song) {
        field(row, uiText("곡 이름", "Track name"), item, "text", uiText("아티스트와 곡 이름", "Artist and track name"));
        field(
          row,
          uiText("YouTube 링크", "YouTube link"),
          item,
          "youtube",
          "https://youtu.be/…",
          "url",
        );
      } else field(row, uiText("글", "Text"), item, "text", uiText("선곡 이야기를 적어보세요", "Tell the story behind your picks"), "area");
      if (i === focus) row.querySelector("input,textarea")?.focus();
    });
  }
  draw();
}
