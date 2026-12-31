/** Every openable model/project ending; one accept list for the whole app. */
export const MODEL_FILE_ACCEPT = ".3mf,.stl,.step,.stp,.scad,.zip,.obj,.amf,.drc,.oltp,.gcode";

const MODEL_FILE_ENDING = /\.(3mf|stl|step|stp|scad|zip|obj|amf|drc|oltp|gcode)$/i;
const NAMED_MODEL_FILE = /\.(stl|oltp|obj|amf|drc)$/i;

export const isNamedModelFile = (name: string) => NAMED_MODEL_FILE.test(name);
export const isStepFile = (name: string) => /\.(step|stp)$/i.test(name);
export const isThreeMfFile = (name: string) => /\.3mf$/i.test(name);
export const isGcodeFile = (name: string) => /\.gcode$/i.test(name);

/** The project has no name yet (`Plater::priv::get_project_name() == "Untitled"`). */
export const unnamedProject = (name: string | null) => name === null || name === "Untitled";

/** Saved project and exported G-code stem: the file name without its ending. */
export const modelFileStem = (name: string) => name.replace(MODEL_FILE_ENDING, "");
