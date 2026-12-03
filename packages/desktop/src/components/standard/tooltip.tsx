import { HoverCard, HoverCardContent, HoverCardTrigger } from '@/components/ui';

interface TextTooltipProps {
  children: React.JSX.Element;
  text: string;
}

export function TextTooltip({ children, text }: TextTooltipProps) {
  return (
    <HoverCard>
      <HoverCardTrigger render={children} />
      <HoverCardContent className="w-auto">{text}</HoverCardContent>
    </HoverCard>
  );
}
