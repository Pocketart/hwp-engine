/** The context menu of a picture: clipboard, picture, place, description. */
import type { ContextMenuItem } from '@/ui/context-menu';
import { t } from '@/i18n/index';
import { FLOATING_WRAPS, type PictureWrap } from './picture-wrap';

export interface PictureMenuState {
  wrap: PictureWrap;
  /** The user cut a part of the picture away. */
  cropped: boolean;
  /** The user locked the object, or its size. */
  locked: boolean;
  /** The picture is in the body, thus not in a table cell, a text box, a header or a footer. */
  inBody: boolean;
}

const command = (commandId: string, more: Partial<ContextMenuItem> = {}): ContextMenuItem =>
  ({ type: 'command', commandId, ...more });
const separator: ContextMenuItem = { type: 'separator' };

function wrapLabel(wrap: PictureWrap): string {
  switch (wrap) {
    case 'InText': return t('menu.context.pictureWrap.InText');
    case 'Square': return t('menu.context.pictureWrap.Square');
    case 'TopAndBottom': return t('menu.context.pictureWrap.TopAndBottom');
    case 'BehindText': return t('menu.context.pictureWrap.BehindText');
    case 'InFrontOfText': return t('menu.context.pictureWrap.InFrontOfText');
  }
}

export function pictureMenuItems(state: PictureMenuState): ContextMenuItem[] {
  const { wrap, locked } = state;
  const wraps: PictureWrap[] = ['InText', ...FLOATING_WRAPS];
  return [
    command('edit:cut'),
    command('edit:copy'),
    command('edit:paste'),
    command('edit:paste-plain'),
    command('insert:picture-delete', { label: t('menu.context.objectDelete') }),
    separator,
    command('insert:picture-crop', { disabled: locked }),
    command('insert:picture-crop-reset', { disabled: locked || !state.cropped }),
    command('insert:picture-replace', { disabled: locked }),
    command('insert:picture-save'),
    separator,
    {
      type: 'submenu',
      label: t('menu.context.pictureWrap'),
      disabled: locked,
      items: wraps.map((value) => command('insert:picture-wrap', {
        label: wrapLabel(value), params: { wrap: value }, checked: value === wrap,
      })),
    },
    {
      type: 'submenu',
      label: t('menu.context.pictureOrder'),
      disabled: !state.inBody || wrap === 'InText',
      items: ['front', 'forward', 'backward', 'back'].map((place) => command(`insert:arrange-${place}`)),
    },
    {
      type: 'submenu',
      label: t('menu.context.pictureTurn'),
      disabled: locked,
      items: [
        command('insert:rotate-cw'), command('insert:rotate-ccw'), separator,
        command('insert:flip-horz'), command('insert:flip-vert'),
      ],
    },
    separator,
    command('insert:caption-toggle', { label: t('menu.context.caption'), disabled: !state.inBody }),
    command('insert:picture-description'),
    command('insert:picture-props', { label: t('menu.context.objectProperties') }),
  ];
}
