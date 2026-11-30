// Exports the user's meal history to CSV or JSON for backup or use in
// other apps (spreadsheets, trainers, etc.).

import { getAllDays } from "./meals";

export interface ExportRow {
  date: string;
  meal: string;
  category: string;
  proteinGrams: number;
  calories: number;
  imageUrl: string;
}

export function buildRows(userId: string): ExportRow[] {
  const rows: ExportRow[] = [];
  for (const day of getAllDays(userId)) {
    for (const m of day.meals) {
      rows.push({
        date: day.date,
        meal: m.name,
        category: m.category,
        proteinGrams: m.protein || 0,
        calories: m.calories || 0,
        imageUrl: m.image || "",
      });
    }
  }
  return rows;
}

function escapeCsv(value: string | number): string {
  const s = String(value);
  if (/[",\n]/.test(s)) return `"${s.replace(/"/g, '""')}"`;
  return s;
}

export function toCsv(userId: string): string {
  const rows = buildRows(userId);
  const header = ["date", "meal", "category", "protein_grams", "calories", "image_url"];
  const lines = [
    header.join(","),
    ...rows.map((r) =>
      [
        r.date,
        escapeCsv(r.meal),
        escapeCsv(r.category),
        r.proteinGrams,
        r.calories,
        escapeCsv(r.imageUrl),
      ].join(",")
    ),
  ];
  return lines.join("\n");
}

export function toJson(userId: string): string {
  return JSON.stringify(
    {
      app: "Protein Calculator and Counter",
      exportedAt: new Date().toISOString(),
      meals: buildRows(userId),
    },
    null,
    2
  );
}

export function download(filename: string, content: string, mime: string): void {
  const blob = new Blob([content], { type: mime });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 2000);
}