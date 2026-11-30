import { useState, useEffect } from "react";
import { getRecentFoods, RecentFood } from "./recentFoodsData";
import { LoggedMeal } from "./meals";
import "./RecentFoods.css";

interface RecentFoodsProps {
  userId: string;
  onAdd: (meal: LoggedMeal) => void;
}

function RecentFoods({ userId, onAdd }: RecentFoodsProps) {
  const [foods, setFoods] = useState<RecentFood[]>([]);
  const [addedId, setAddedId] = useState<string | null>(null);

  useEffect(() => {
    setFoods(getRecentFoods(userId));
  }, [userId]);

  function handleAdd(food: RecentFood) {
    const meal: LoggedMeal = {
      id: `recent-${food.id}-${Date.now()}`,
      name: food.name,
      protein: food.protein,
      image: food.image,
      category: food.category,
      calories: food.calories,
    };
    onAdd(meal);
    setAddedId(food.id);
    setTimeout(() => setAddedId(null), 700);
  }

  if (foods.length === 0) {
    return (
      <div className="recent-empty">
        <p>No recently added foods yet.</p>
        <span>Add meals from any tab and they'll appear here for quick re-use.</span>
      </div>
    );
  }

  return (
    <div className="recent-list">
      {foods.map((food) => (
        <div
          className={`recent-item${addedId === food.id ? " added" : ""}`}
          key={food.id}
        >
          {food.image ? (
            <img className="recent-thumb" src={food.image} alt={food.name} />
          ) : (
            <div className="recent-thumb recent-thumb-fallback" />
          )}
          <div className="recent-info">
            <div className="recent-name-row">
              <strong>{food.name}</strong>
              {food.useCount > 1 && (
                <span className="recent-count">×{food.useCount}</span>
              )}
            </div>
            <span className="recent-meta">
              {food.calories} kcal · {food.protein}g protein
              {food.source ? ` · ${food.source}` : ""}
            </span>
          </div>
          <button
            type="button"
            className="recent-add"
            onClick={() => handleAdd(food)}
            disabled={addedId === food.id}
          >
            {addedId === food.id ? "Added" : "Add"}
          </button>
        </div>
      ))}
    </div>
  );
}

export default RecentFoods;
