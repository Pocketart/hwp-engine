import { evaluateFormAction } from '../../../rhwp-shared/forms/action-runtime.ts';

self.onmessage = ({ data }) => {
  try { self.postMessage({ result: evaluateFormAction(data) }); }
  catch { self.postMessage({ error: 'FORM_ACTION_SCRIPT: The command is unknown or over the limit of its run.' }); }
};
