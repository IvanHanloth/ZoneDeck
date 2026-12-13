// 访问密码的设置、关闭与校验，以及「核心在等密码」时的提示与跟进。
//
// 明文只经过这里的函数参数，不进任何 store、日志或埋点；存下的是后端给的加盐哈希。

import {invoke} from "../ipc/index.js";
import {app} from "./app.svelte.js";
import {deckById} from "./decks.svelte.js";
import {flushSave, scheduleSave} from "./save.svelte.js";

/** 输入是否与这一组磁盘上的访问密码相符。先写完未落盘的改动，校验的才是界面上这一份。 */
export async function verifyGuard(id, steps) {
  await flushSave();
  return !!(await invoke("guard_verify", {groupId: id, steps}));
}

/** 给这一组设上新密码并立即落盘；返回是否成功。 */
export async function setGuard(id, method, steps) {
  const guard = await invoke("guard_create", {method, steps});
  // 等待期间配置可能整份重读过，按 id 重新找。
  const group = deckById(id);
  if (!guard || !group) return false;
  group.guard = guard;
  return saveNow();
}

/** 关闭这一组的访问密码并立即落盘；须先通过 {@link verifyGuard}。返回是否成功。 */
export async function clearGuard(id) {
  const group = deckById(id);
  if (!group) return false;
  delete group.guard;
  return saveNow();
}

function saveNow() {
  if (!app.config) return false;
  scheduleSave(0);
  return flushSave();
}
