import { mount } from "@vue/test-utils";
import { describe, expect, it } from "vitest";
import type { Catalog, Recipe } from "../api";
import RecipeForm from "./RecipeForm.vue";

const catalog: Catalog = {
  terrains: [
    { id: "coastal-village", name: "Прибрежная деревня", kind: "coastal-village", group: "Антропогенные", description: "", plantType: null },
    { id: "forest", name: "Лес", kind: "forest", group: "Сухие", description: "", plantType: null },
  ],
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
  it("filters terrains by label and ID and keeps the manual settings", async () => {
    const wrapper = mount(RecipeForm, {
      props: { catalog, recipe, outputDir: "", issues: [], running: false },
    });
    await wrapper.get("#mode-terrain").trigger("click");
    const selected = { ...recipe, terrain: "coastal-village" };
    expect(wrapper.emitted("update:recipe")?.[0]).toEqual([selected]);
    await wrapper.setProps({ recipe: selected });
    expect(wrapper.find("#field-landscape").exists()).toBe(false);
    expect(wrapper.find("#field-element-building").exists()).toBe(false);
    expect(wrapper.text()).toContain("Антропогенные");
    await wrapper.get("#field-terrain").setValue("ДЕРЕВНЯ");
    expect(wrapper.findAll("[data-terrain]")).toHaveLength(1);
    await wrapper.get("#field-terrain").setValue("forest");
    await wrapper.get('[data-terrain="forest"]').trigger("click");
    expect(wrapper.emitted("update:recipe")?.[1]).toEqual([{ ...recipe, terrain: "forest" }]);
    await wrapper.get(".mode button").trigger("click");
    expect(wrapper.emitted("update:recipe")?.[2]).toEqual([{ ...recipe, terrain: undefined }]);
  });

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
