/** Game icon with a letter fallback while the image loads or is missing. */
export function GameThumb({ name, icon }: { name: string; icon?: string }) {
  if (icon) {
    return <img className="game-thumb game-thumb-img" src={icon} alt="" aria-hidden="true" />;
  }
  return (
    <span className="game-thumb" aria-hidden="true">
      {name.slice(0, 1).toUpperCase() || "?"}
    </span>
  );
}
