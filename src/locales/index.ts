import common from "./common";
import app from "./app";
import data from "./data";
import models from "./models";
import ui from "./ui";
import tasks from "./tasks";
import { canvas, graph, graphPage, ontology, overview } from "./graph";
import { note, source, visual, voice } from "./source";
import { names, network, review } from "./names";
import { rail, settings } from "./settings";
import guide from "./guide";
import { entityPage, map, queue, startup } from "./entities";
import { assist, audio, calendar, evidence, feedback, look, notes } from "./panels";

export type { Msg, Params } from "./types";
export const messages = { common, app, data, models, ui, tasks, graph, graphPage, canvas, ontology, overview, source, note, voice, visual, names, review, network, settings, rail, assist, evidence, feedback, notes, look, calendar, audio, guide, queue, entityPage, map, startup };
