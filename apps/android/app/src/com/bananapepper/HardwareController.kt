package com.bananapepper

import android.content.Context
import android.hardware.input.InputManager
import android.os.Handler
import android.os.Looper
import android.view.InputDevice
import android.view.KeyEvent
import android.view.MotionEvent
import kotlin.math.abs

/** Android device reading only; game actions and aiming remain in the guest adapters. */
class HardwareController(context: Context, private val send: (String)->Unit) : InputManager.InputDeviceListener {
    private val manager=context.getSystemService(Context.INPUT_SERVICE) as InputManager
    private data class State(var buttons:Int=0,var hats:Int=0,val axes:IntArray=IntArray(6),val analogTriggers:BooleanArray=BooleanArray(2))
    private val states=mutableMapOf<Int,State>()
    init { manager.registerInputDeviceListener(this,Handler(Looper.getMainLooper())) }
    private fun gamepad(device:InputDevice?)=device!=null && (device.sources and InputDevice.SOURCE_GAMEPAD==InputDevice.SOURCE_GAMEPAD || device.sources and InputDevice.SOURCE_JOYSTICK==InputDevice.SOURCE_JOYSTICK)
    private fun state(device:InputDevice?)=State(analogTriggers=booleanArrayOf(
        device?.getMotionRange(MotionEvent.AXIS_LTRIGGER)!=null || device?.getMotionRange(MotionEvent.AXIS_BRAKE)!=null,
        device?.getMotionRange(MotionEvent.AXIS_RTRIGGER)!=null || device?.getMotionRange(MotionEvent.AXIS_GAS)!=null))
    fun key(e:KeyEvent):Boolean {
        if(!gamepad(e.device) && e.source and InputDevice.SOURCE_GAMEPAD!=InputDevice.SOURCE_GAMEPAD)return false
        val mask=when(e.keyCode) {
            KeyEvent.KEYCODE_DPAD_UP->1; KeyEvent.KEYCODE_DPAD_DOWN->2; KeyEvent.KEYCODE_DPAD_LEFT->4; KeyEvent.KEYCODE_DPAD_RIGHT->8
            KeyEvent.KEYCODE_BUTTON_START->16; KeyEvent.KEYCODE_BUTTON_SELECT->32
            KeyEvent.KEYCODE_BUTTON_THUMBL->64; KeyEvent.KEYCODE_BUTTON_THUMBR->128
            KeyEvent.KEYCODE_BUTTON_L1->256; KeyEvent.KEYCODE_BUTTON_R1->512
            KeyEvent.KEYCODE_BUTTON_A->4096; KeyEvent.KEYCODE_BUTTON_B->8192; KeyEvent.KEYCODE_BUTTON_X->16384; KeyEvent.KEYCODE_BUTTON_Y->32768
            KeyEvent.KEYCODE_BUTTON_L2->65536; KeyEvent.KEYCODE_BUTTON_R2->131072
            else->return false
        }
        val s=states.getOrPut(e.deviceId){state(e.device)}
        if(e.action==KeyEvent.ACTION_DOWN)s.buttons=s.buttons or mask else if(e.action==KeyEvent.ACTION_UP)s.buttons=s.buttons and mask.inv()
        publish(); return true
    }
    fun motion(e:MotionEvent):Boolean {
        if(e.source and InputDevice.SOURCE_JOYSTICK!=InputDevice.SOURCE_JOYSTICK || e.actionMasked!=MotionEvent.ACTION_MOVE)return false
        val device=e.device?:return false
        val s=states.getOrPut(e.deviceId){state(e.device)}
        fun axis(primary:Int,fallback:Int=primary,trigger:Boolean=false):Int {
            val range=device.getMotionRange(primary,e.source)?:device.getMotionRange(fallback,e.source)?:return 0
            val value=e.getAxisValue(range.axis)
            if(trigger)return (((value-range.min)/(range.max-range.min))*255).toInt().coerceIn(0,255)
            if(abs(value)<=range.flat)return 0
            return (value/(if(value<0)-range.min else range.max)*32767).toInt().coerceIn(-32767,32767)
        }
        s.axes[0]=axis(MotionEvent.AXIS_X); s.axes[1]=-axis(MotionEvent.AXIS_Y)
        s.axes[2]=axis(MotionEvent.AXIS_Z,MotionEvent.AXIS_RX); s.axes[3]=-axis(MotionEvent.AXIS_RZ,MotionEvent.AXIS_RY)
        s.axes[4]=axis(MotionEvent.AXIS_LTRIGGER,MotionEvent.AXIS_BRAKE,true); s.axes[5]=axis(MotionEvent.AXIS_RTRIGGER,MotionEvent.AXIS_GAS,true)
        val x=e.getAxisValue(MotionEvent.AXIS_HAT_X); val y=e.getAxisValue(MotionEvent.AXIS_HAT_Y)
        s.hats=(if(x<-.5f)4 else if(x>.5f)8 else 0) or (if(y<-.5f)1 else if(y>.5f)2 else 0)
        publish(); return true
    }
    private fun publish() {
        var buttons=0; val axes=IntArray(6)
        for(s in states.values) {
            buttons=buttons or s.buttons or s.hats
            for(i in axes.indices)if(abs(s.axes[i])>abs(axes[i]))axes[i]=s.axes[i]
            // Some pads emit both analog travel and a digital trigger key.
            // Keep analog travel intact; use the key only on digital-only pads.
            if(!s.analogTriggers[0] && s.buttons and 65536!=0)axes[4]=255
            if(!s.analogTriggers[1] && s.buttons and 131072!=0)axes[5]=255
        }
        send("p ${if(states.isEmpty())0 else 1} $buttons ${axes.joinToString(" ")}\n")
    }
    fun reset() { states.clear(); publish() }
    fun close() { reset(); manager.unregisterInputDeviceListener(this) }
    override fun onInputDeviceRemoved(id:Int) { states.remove(id); publish() }
    override fun onInputDeviceChanged(id:Int) { states.remove(id); publish() }
    override fun onInputDeviceAdded(id:Int) {}
}

object ScreenControls {
    fun visible(context:Context,id:String)=context.getSharedPreferences("screen_controls",Context.MODE_PRIVATE).getBoolean(id,true)
    fun save(context:Context,id:String,visible:Boolean) { context.getSharedPreferences("screen_controls",Context.MODE_PRIVATE).edit().putBoolean(id,visible).apply() }
}
