// Tracks the most recently added foods per user (up to 20).
// People tend to eat the same foods repeatedly, so this gives them
// a one-tap re-add list without needing to search or scan again.

import { LoggedMeal } from "./meals";

export interface RecentFood {
  id: string;
  name: string;
  calories: number;
  protein: number;
  image: string;
  category: string;
  carbs?: number;
  fat?: number;
  fiber?: number;
  source: string; // "recipe" | "search" | "scan" | "barcode"
  lastUsed: number;
  useCount: number;
}

const MAX = 20;

function keyFor(userId: string): string {
  return `protein.recent.${userId}`;
}

function read(userId: string): RecentFood[] {
  try {
    const raw = localStorage.getItem(keyFor(userId));
    return raw ? (JSON.parse(raw) as RecentFood[]) : [];
  } catch {
    return [];
  }
}

function write(userId: string, list: RecentFood[]): void {
  localStorage.setItem(keyFor(userId), JSON.stringify(list));
}

// Determine a stable key for a food so repeats are grouped together.
function foodKey(name: string, category: string): string {
  return `${name.toLowerCase().trim()}|${category.toLowerCase().trim()}`;
}

// Call this whenever a meal is added from any source (recipe, search, scan, barcode).
export function trackRecentFood(
  userId: string,
  meal: LoggedMeal,
  source: string
): void {
  const list = read(userId);
  const key = foodKey(meal.name, meal.category);
  const existing = list.find((f) => foodKey(f.name, f.category) === key);

  if (existing) {
    existing.lastUsed = Date.now();
    existing.useCount += 1;
    existing.calories = meal.calories || existing.calories;
    existing.protein = meal.protein || existing.protein;
    existing.carbs = meal.carbs ?? existing.carbs;
    existing.fat = meal.fat ?? existing.fat;
    existing.fiber = meal.fiber ?? existing.fiber;
    if (meal.image) existing.image = meal.image;
  } else {
    list.unshift({
      id: meal.id,
      name: meal.name,
      calories: meal.calories || 0,
      protein: meal.protein || 0,
      image: meal.image,
      category: meal.category,
      carbs: meal.carbs,
      fat: meal.fat,
      fiber: meal.fiber,
      source,
      lastUsed: Date.now(),
      useCount: 1,
    });
  }

  // Keep sorted by most recent and cap at MAX.
  list.sort((a, b) => b.lastUsed - a.lastUsed);
  write(userId, list.slice(0, MAX));
}

export function getRecentFoods(userId: string): RecentFood[] {
  return read(userId).sort((a, b) => b.lastUsed - a.lastUsed);
}
