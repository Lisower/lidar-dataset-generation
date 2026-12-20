import { mount } from "@vue/test-utils";
import { describe, expect, it } from "vitest";
import type { Catalog, Recipe } from "../api";
import RecipeForm from "./RecipeForm.vue";

const catalog: Catalog = {
  landscapes: [{ id: "plain", kind: "plain", name: "равнина", description: "", plantType: null }],
  buildings: [
    { id: "rectangular", kind: "rectangular", name: "Прямоугольный", description: "", plantType: null },
  ],
  plants: [
    { id: "bush", kind: "bush", name: "куст", description: "", plantType: "bush" },
  ],
};

const recipe: Recipe = {
  scenes: 2,
  seed: 42,
  landscape: "plain",
  maxSlopeDeg: 25,
  elements: [{ kind: "building", presetId: "rectangular", count: 0 }],
};

describe("RecipeForm", () => {
  it("sends a whole-form error to the first count field, not the preset list", async () => {
    const wrapper = mount(RecipeForm, {
      attachTo: document.body,
      props: {
        catalog,
        presetsRoot: "/presets",
        recipe,
        outputDir: "/tmp/out",
        issues: [{ field: "elements", message: "во всех элементах нулевое количество" }],
        running: false,
      },
    });
    await wrapper.find(".validation-summary button").trigger("click");
    expect(document.activeElement?.id).toBe("field-element-building-count");
    wrapper.unmount();
  });
});

it("sets terrain weights and stations without changing the manual recipe", async () => {
  const wrapper = mount(RecipeForm, {
    props: {
      catalog: { ...catalog, terrains: [
        { ...catalog.landscapes[0], id: "field", name: "Поле" },
        { ...catalog.landscapes[0], id: "forest", name: "Лес" },
      ] },
      recipe, outputDir: "/tmp/out", issues: [], running: false,
    },
  });
  const latest = () => wrapper.emitted("update:recipe")!.at(-1)![0] as Recipe;
  await wrapper.get("#scan").setValue(true);
  await wrapper.setProps({ recipe: latest() });
  expect(wrapper.find("#field-landscape").exists()).toBe(false);
  await wrapper.findAll("details input")[1].setValue(3);
  expect(latest().scan?.weights).toEqual({ field: 1, forest: 3 });
  await wrapper.setProps({ recipe: latest() });
  await wrapper.get('input[max="16"]').setValue(2);
  expect(latest().scan?.stations).toBe(2);
  await wrapper.get("#scan").setValue(false);
  expect(latest().scan).toBeUndefined();
  expect(latest().elements).toEqual(recipe.elements);
});
