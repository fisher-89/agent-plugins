/** 边箭头 marker：实心三角，`refX` 让尖端贴合路径终点；填充色随边描边。 */
export function EdgeArrowMarker({ id, color }: { id: string; color: string }): React.JSX.Element {
  return (
    <defs>
      <marker
        id={id}
        viewBox="0 0 10 10"
        refX="8"
        refY="5"
        markerWidth="12"
        markerHeight="12"
        orient="auto-start-reverse"
      >
        <path d="M 0 1.5 L 8 5 L 0 8.5 z" fill={color} />
      </marker>
    </defs>
  );
}
