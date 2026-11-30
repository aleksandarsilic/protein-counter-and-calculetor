// Maps recognized food labels to an approximate calorie AND protein estimate
// per serving. Unrecognized meals fall back to a generic estimate.
// Estimates are intentionally rough — the user can adjust before adding.

export interface FoodEntry {
  name: string;
  calories: number; // kcal per serving
  protein: number; // grams per serving
}

// [keyword, display name, calories, protein grams]
const FOOD_MAP: [string, string, number, number][] = [
  ["pizza", "Pizza", 285, 12],
  ["hotdog", "Hot dog", 290, 10],
  ["bagel", "Bagel", 250, 9],
  ["pretzel", "Pretzel", 165, 4],
  ["burrito", "Burrito", 400, 15],
  ["taco", "Taco", 220, 10],
  ["french loaf", "Bread", 265, 9],
  ["bread", "Bread", 265, 9],
  ["brioche", "Brioche", 300, 8],
  ["meat loaf", "Meat loaf", 350, 18],
  ["ham", "Ham", 145, 15],
  ["carbonara", "Pasta carbonara", 500, 18],
  ["pot pie", "Pot pie", 380, 12],
  ["mashed potato", "Mashed potato", 210, 4],
  ["french fries", "Fries", 312, 4],
  ["cucumber", "Cucumber", 15, 1],
  ["corn", "Corn", 90, 3],
  ["acorn squash", "Acorn squash", 115, 2],
  ["banana", "Banana", 105, 1],
  ["apple", "Apple", 95, 0],
  ["orange", "Orange", 62, 1],
  ["lemon", "Lemon", 17, 0],
  ["strawberry", "Strawberries", 50, 1],
  ["pineapple", "Pineapple", 82, 1],
  ["pomegranate", "Pomegranate", 234, 5],
  ["fig", "Fig", 37, 0],
  ["peach", "Peach", 59, 1],
  ["watermelon", "Watermelon", 46, 1],
  ["plate", "Meal on a plate", 400, 25],
  ["guacamole", "Guacamole", 230, 3],
  ["cheeseburger", "Cheeseburger", 540, 28],
  ["burger", "Burger", 540, 28],
  ["sandwich", "Sandwich", 350, 20],
  ["salad", "Salad", 250, 8],
  ["soup", "Soup", 150, 8],
];

export function estimateFromLabel(label: string): FoodEntry | null {
  if (!label) return null;
  const lower = label.toLowerCase();
  for (const [keyword, name, calories, protein] of FOOD_MAP) {
    if (lower.includes(keyword)) {
      return { name, calories, protein };
    }
  }
  // A plate/menu/food-like label with no specific match.
  if (
    lower.includes("food") ||
    lower.includes("dish") ||
    lower.includes("meal") ||
    lower.includes("grocer") ||
    lower.includes("menu")
  ) {
    return { name: "Recognized meal", calories: 400, protein: 25 };
  }
  return null;
}

export const DEFAULT_ESTIMATE: FoodEntry = { name: "Estimated meal", calories: 400, protein: 25 };