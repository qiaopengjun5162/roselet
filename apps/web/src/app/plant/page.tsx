"use client";

// 三步各占一个视图文件，状态与动作集中在 use-plant-flow。
// 这里只做路由式的分发：一个 hook 实例，同一份真相。
import { usePlantFlow } from "./use-plant-flow";
import { ColorStep, SuccessStep, WriteStep } from "./plant-views";

export default function PlantPage() {
  const flow = usePlantFlow();

  if (flow.step === "color") return <ColorStep flow={flow} />;
  if (flow.step === "success") return <SuccessStep flow={flow} />;
  return <WriteStep flow={flow} />;
}
