package com.bananapepper

import android.content.Context
import android.graphics.Color

/** Same names, accent colors and neutral surfaces as desktop appearance.rs. */
object Appearance {
    data class Theme(val id:String,val label:String,val accent:Int)
    val themes=listOf(
        Theme("teal","Classic teal",Color.rgb(72,213,188)),
        Theme("fiery-red","Fiery red",Color.rgb(255,102,68)),
        Theme("midnight-blue","Midnight blue",Color.rgb(117,174,255)),
        Theme("emerald","Emerald",Color.rgb(77,220,143)),
        Theme("lime","Electric lime",Color.rgb(190,230,90)),
        Theme("amber","Arcade amber",Color.rgb(255,184,65)),
        Theme("gold","Golden hour",Color.rgb(239,208,112)),
        Theme("tangerine","Tangerine",Color.rgb(255,153,78)),
        Theme("rose","Rose",Color.rgb(255,137,165)),
        Theme("magenta","Neon magenta",Color.rgb(244,111,220)),
        Theme("violet","Ultraviolet",Color.rgb(185,139,255)),
        Theme("lavender","Lavender",Color.rgb(201,183,255)),
        Theme("cyan","Electric cyan",Color.rgb(77,222,246)),
        Theme("ice","Arctic ice",Color.rgb(168,225,244)),
        Theme("ocean","Ocean",Color.rgb(72,176,223)),
        Theme("slate","Silver slate",Color.rgb(191,203,220)),
        Theme("copper","Copper",Color.rgb(225,166,126)),
        Theme("mint","Mint",Color.rgb(157,236,201))
    )
    const val panel=0xff1b1b1b.toInt()
    const val raised=0xff1d1d1d.toInt()
    const val sidebar=0xff191919.toInt()
    const val control=0xff414141.toInt()
    const val ink=0xffd7d7d7.toInt()
    const val muted=0xffb4b4b4.toInt()
    fun apply(activity:android.app.Activity) {
        val name="BananaTheme_"+theme(activity).id.replace('-', '_')
        val style=activity.resources.getIdentifier(name,"style",activity.packageName)
        if(style!=0)activity.theme.applyStyle(style,true)
    }
    fun theme(context:Context)=themes.firstOrNull {
        it.id==context.getSharedPreferences("library",Context.MODE_PRIVATE).getString("theme","teal")
    }?:themes.first()
}
