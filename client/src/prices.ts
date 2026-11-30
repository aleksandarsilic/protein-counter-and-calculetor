// Optional user-entered price (per 100 g) for foods, used to rank
// protein-per-dollar value. Keyed by the stable food key (name|category),
// so the same food always shares one price across recent/custom entries.

export interface FoodPrice {
  key: string;
  name: string;
  pricePer100g: number; // dollars
  updatedAt: number;
}

function keyFor(userId: string): string {
  return `protein.prices.${userId}`;
}

export function foodKey(name: string, category: string): string {
  return `${name.toLowerCase().trim()}|${category.toLowerCase().trim()}`;
}

function readAll(userId: string): FoodPrice[] {
  try {
    const raw = localStorage.getItem(keyFor(userId));
    return raw ? (JSON.parse(raw) as FoodPrice[]) : [];
  } catch {
    return [];
  }
}

function write(userId: string, list: FoodPrice[]): void {
  localStorage.setItem(keyFor(userId), JSON.stringify(list));
}

export function getPrice(userId: string, key: string): number | null {
  const found = readAll(userId).find((p) => p.key === key);
  return found ? found.pricePer100g : null;
}

export function setPrice(
  userId: string,
  key: string,
  name: string,
  pricePer100g: number
): FoodPrice[] {
  const list = readAll(userId).filter((p) => p.key !== key);
  list.push({ key, name, pricePer100g, updatedAt: Date.now() });
  write(userId, list);
  return list;
}

export function getAllPrices(userId: string): Record<string, FoodPrice> {
  const map: Record<string, FoodPrice> = {};
  for (const p of readAll(userId)) map[p.key] = p;
  return map;
}