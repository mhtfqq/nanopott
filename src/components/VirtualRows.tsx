import { useVirtualizer } from "@tanstack/react-virtual";
import { useRef, type ReactNode } from "react";

export interface VirtualRow {
  key: string;
  /** Expected height in pixels; the real height is measured once the row is shown. */
  height: number;
  render: () => ReactNode;
}

/** A scrolling list that only draws the rows on screen, so groups of thousands stay fast. */
export function VirtualRows({ rows }: { rows: VirtualRow[] }) {
  const scroller = useRef<HTMLDivElement>(null);
  const virtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => scroller.current,
    estimateSize: (index) => rows[index].height,
    getItemKey: (index) => rows[index].key,
    overscan: 3,
    paddingStart: 20,
  });

  return (
    <div ref={scroller} className="flex-1 min-h-0 overflow-y-auto px-5">
      <div style={{ height: virtualizer.getTotalSize() }} className="relative">
        {virtualizer.getVirtualItems().map((item) => (
          <div
            key={item.key}
            ref={virtualizer.measureElement}
            data-index={item.index}
            style={{ transform: `translateY(${item.start}px)` }}
            className="absolute top-0 inset-x-0"
          >
            {rows[item.index].render()}
          </div>
        ))}
      </div>
    </div>
  );
}
