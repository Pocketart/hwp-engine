import type { CommandDef } from '../types';
import { switchLanguage, type LanguageChoice } from '../../ui/language-setting';
import { OptionsDialog } from '../../ui/options-dialog';

import { t } from '../../i18n/index.ts';
export const toolCommands: CommandDef[] = [
  {
    id: 'tool:options',
    opensDialog: true,
    label: t('command.tool.options.label'),
    execute(services) {
      const dlg = new OptionsDialog(services.eventBus, () => {
        if (!services.wasm.pageCount) return [];
        return services.wasm.getDocumentFontCandidates();
      });
      dlg.show();
    },
  },
  {
    // The items of a list give the language. Without one, for example from the search of commands, the options open.
    // A script does not run it, because a restart can ask about unsaved changes.
    id: 'tool:language',
    opensDialog: true,
    label: t('command.tool.language.label'),
    execute(services, params) {
      if (typeof params?.language === 'string') void switchLanguage(params.language as LanguageChoice);
      else new OptionsDialog(services.eventBus).show();
    },
  },
];
