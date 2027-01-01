import type { CommandDef } from '../types';
import { t } from '../../i18n/index.ts';

export const helpCommands: CommandDef[] = [
  {
    id: 'help:search',
    opensDialog: true,
    label: t('command.help.search.label'),
    icon: 'icon-find',
    shortcutLabel: 'Ctrl+/',
    execute: (services) => services.eventBus.emit('open-command-search'),
  },
  {
    id: 'help:shortcuts',
    opensDialog: true,
    label: t('command.help.shortcuts.label'),
    shortcutLabel: 'F1',
    execute: (services) => services.eventBus.emit('open-shortcuts'),
  },
];
