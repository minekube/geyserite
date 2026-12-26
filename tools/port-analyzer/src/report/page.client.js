// Filters the table of classes. The page is complete without it.
const rows = [...document.querySelectorAll("#classes tbody tr")];
const find = (id) => document.getElementById(id);
const update = () => {
  const words = find("search").value.toLowerCase().split(/\s+/).filter(Boolean);
  const [area, state] = [find("area").value, find("state").value];
  let shown = 0;
  for (const row of rows) {
    const fits = words.every((word) => row.dataset.text.includes(word)) && (!area || row.dataset.area === area) && (!state || row.dataset.state.split(" ").includes(state));
    row.hidden = !fits;
    if (fits) shown++;
  }
  find("shown").textContent = `${shown.toLocaleString("en-US")} classes`;
};
for (const id of ["search", "area", "state"]) find(id).addEventListener("input", update);
update();
