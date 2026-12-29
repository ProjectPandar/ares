/** `GizmoObjectManipulation` unit constants (`GizmoObjectManipulation.cpp:55-58`). */
export const MM_TO_IN = 0.0393700787;
export const IN_TO_MM = 25.4;
export const OZ_TO_G = 28.34952;
export const G_TO_OZ = 0.035274;

export const lengthToDisplay = (mm: number, useInches: boolean) => (useInches ? mm * MM_TO_IN : mm);
export const lengthFromDisplay = (value: number, useInches: boolean) => (useInches ? value * IN_TO_MM : value);
export const lengthUnit = (useInches: boolean) => (useInches ? "in" : "mm");
