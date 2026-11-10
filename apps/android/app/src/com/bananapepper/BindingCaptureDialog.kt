package com.bananapepper

import android.app.AlertDialog
import android.content.Context
import android.os.Handler
import android.os.Looper
import android.view.KeyEvent
import android.view.MotionEvent
import android.widget.Toast
import org.json.JSONArray
import org.json.JSONObject

/** Captures Android input; Rust supplies canonical names and validates the edit. */
class BindingCaptureDialog(
    context:Context, private val action:JSONObject, buttons:JSONArray,
    private val captured:(String,BindingCaptureDialog)->Unit, manual:()->Unit
) : AlertDialog(context) {
    private val handler=Handler(Looper.getMainLooper())
    private var controller:HardwareController?=null
    private var waiting=true
    private var previous=0
    private val names=(0 until buttons.length()).map { buttons.getJSONObject(it) }.map { it.getInt("mask") to it.getString("name") }
    private val prompt="Current: ${action.getString("value")}\n\nPress the new ${if(action.getBoolean("pad_only"))"controller button" else "controller button or keyboard key"}. Back or Escape cancels."
    private val timeout=Runnable { Toast.makeText(context,"No button detected. Try again.",Toast.LENGTH_SHORT).show(); dismiss() }
    init {
        setTitle(action.getString("label")); setMessage(prompt)
        setButton(BUTTON_NEGATIVE,"Cancel") { _,_-> }
        setButton(BUTTON_NEUTRAL,"Type names…") { _,_->manual() }
        setCanceledOnTouchOutside(false)
    }
    override fun onStart() {
        super.onStart()
        controller=HardwareController(context) { line ->
            val state=line.trim().split(' ')
            var mask=state[2].toInt()
            if(state[7].toInt()>=64)mask=mask or 65536
            if(state[8].toInt()>=64)mask=mask or 131072
            val pressed=mask and previous.inv(); previous=mask
            names.firstOrNull { it.first and pressed!=0 }?.let { accept(it.second) }
        }
        handler.postDelayed(timeout,15000)
    }
    private fun accept(name:String) {
        if(!waiting)return
        waiting=false; handler.removeCallbacks(timeout); setMessage("Saving $name…")
        captured(name,this)
    }
    fun saved(error:String?) {
        if(!isShowing)return
        if(error==null)dismiss() else {
            setMessage("$error\n\n$prompt"); waiting=true
            handler.postDelayed(timeout,15000)
        }
    }
    override fun dispatchKeyEvent(event:KeyEvent):Boolean {
        if(event.keyCode==KeyEvent.KEYCODE_BACK || event.keyCode==KeyEvent.KEYCODE_ESCAPE) {
            if(event.action==KeyEvent.ACTION_UP)dismiss(); return true
        }
        if(event.repeatCount>0 || !waiting)return true
        if(controller?.key(event)==true)return true
        if(event.action==KeyEvent.ACTION_DOWN)keyboardName(event.keyCode)?.let { accept(it); return true }
        return super.dispatchKeyEvent(event)
    }
    override fun dispatchGenericMotionEvent(event:MotionEvent):Boolean =
        if(controller?.motion(event)==true)true else super.dispatchGenericMotionEvent(event)
    override fun onStop() {
        waiting=false; handler.removeCallbacksAndMessages(null); controller?.close(); controller=null
        super.onStop()
    }
    private fun keyboardName(code:Int):String? = when(code) {
        in KeyEvent.KEYCODE_A..KeyEvent.KEYCODE_Z->('A'.code+code-KeyEvent.KEYCODE_A).toChar().toString()
        in KeyEvent.KEYCODE_0..KeyEvent.KEYCODE_9->(code-KeyEvent.KEYCODE_0).toString()
        in KeyEvent.KEYCODE_F1..KeyEvent.KEYCODE_F12->"F${code-KeyEvent.KEYCODE_F1+1}"
        in KeyEvent.KEYCODE_NUMPAD_0..KeyEvent.KEYCODE_NUMPAD_9->"Keypad${code-KeyEvent.KEYCODE_NUMPAD_0}"
        KeyEvent.KEYCODE_ENTER->"Enter"; KeyEvent.KEYCODE_SPACE->"Space"; KeyEvent.KEYCODE_TAB->"Tab"
        KeyEvent.KEYCODE_DPAD_UP->"Up"; KeyEvent.KEYCODE_DPAD_DOWN->"Down"; KeyEvent.KEYCODE_DPAD_LEFT->"Left"; KeyEvent.KEYCODE_DPAD_RIGHT->"Right"
        KeyEvent.KEYCODE_DEL->"Backspace"; KeyEvent.KEYCODE_FORWARD_DEL->"Delete"; KeyEvent.KEYCODE_INSERT->"Insert"
        KeyEvent.KEYCODE_MOVE_HOME->"Home"; KeyEvent.KEYCODE_MOVE_END->"End"; KeyEvent.KEYCODE_PAGE_UP->"PageUp"; KeyEvent.KEYCODE_PAGE_DOWN->"PageDown"
        KeyEvent.KEYCODE_SHIFT_LEFT->"LeftShift"; KeyEvent.KEYCODE_SHIFT_RIGHT->"RightShift"; KeyEvent.KEYCODE_CTRL_LEFT->"LeftCtrl"; KeyEvent.KEYCODE_CTRL_RIGHT->"RightCtrl"
        KeyEvent.KEYCODE_ALT_LEFT->"LeftAlt"; KeyEvent.KEYCODE_ALT_RIGHT->"RightAlt"
        KeyEvent.KEYCODE_COMMA->"Comma"; KeyEvent.KEYCODE_PERIOD->"Period"; KeyEvent.KEYCODE_MINUS->"Minus"; KeyEvent.KEYCODE_EQUALS->"Equals"
        KeyEvent.KEYCODE_LEFT_BRACKET->"LeftBracket"; KeyEvent.KEYCODE_RIGHT_BRACKET->"RightBracket"; KeyEvent.KEYCODE_BACKSLASH->"Backslash"
        KeyEvent.KEYCODE_SEMICOLON->"Semicolon"; KeyEvent.KEYCODE_APOSTROPHE->"Quote"; KeyEvent.KEYCODE_SLASH->"Slash"; KeyEvent.KEYCODE_GRAVE->"Backquote"
        KeyEvent.KEYCODE_NUMPAD_ENTER->"KeypadEnter"; KeyEvent.KEYCODE_NUMPAD_ADD->"KeypadPlus"; KeyEvent.KEYCODE_NUMPAD_SUBTRACT->"KeypadMinus"
        KeyEvent.KEYCODE_NUMPAD_MULTIPLY->"KeypadMultiply"; KeyEvent.KEYCODE_NUMPAD_DIVIDE->"KeypadDivide"; KeyEvent.KEYCODE_NUMPAD_DOT->"KeypadPeriod"
        else->null
    }
}
