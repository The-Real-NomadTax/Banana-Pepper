package com.bananapepper

import android.app.*
import android.content.*
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.net.Uri
import android.os.*
import android.provider.DocumentsContract
import android.provider.OpenableColumns
import android.view.*
import android.widget.*
import org.json.*
import java.io.File
import java.util.concurrent.Executors

/** Native Kotlin library backed by the Rust game registry. */
class MainActivity : Activity() {
    private val worker=Executors.newSingleThreadExecutor()
    private val handler=Handler(Looper.getMainLooper())
    private lateinit var cards:LinearLayout
    private lateinit var content:LinearLayout
    private lateinit var status:TextView
    private lateinit var progress:ProgressBar
    private lateinit var importButton:Button
    private var entries=JSONArray()
    private var busy=false
    private var pendingImport:String?=null
    private var selectedFilter="my"
    private var selectedGame:String?=null
    private var settingsTab:String?=null
    private var query=""
    private var exporting=false
    private val prefs by lazy { getSharedPreferences("library",MODE_PRIVATE) }
    private val ink=Appearance.ink
    private val muted=Appearance.muted
    private val accent get()=Appearance.theme(this).accent
    private fun added()=prefs.getStringSet("added",emptySet())!!.toMutableSet()
    override fun onCreate(state:Bundle?) {
        Appearance.apply(this)
        super.onCreate(state)
        pendingImport=state?.getString("import")
        selectedGame=state?.getString("game")
        settingsTab=state?.getString("tab")
        selectedFilter=state?.getString("filter")?:"my"
        query=state?.getString("query")?:""
        exporting=state?.getBoolean("exporting")?:false
        buildPage()
        if(!RuntimeInstaller.installed(this)) task("Installing runtime…", {
            RuntimeInstaller.install(this) { message,pct -> handler.post { status.text=message; progress.isIndeterminate=pct<0; if(pct>=0)progress.progress=pct } }
        }) else refresh()
    }
    private fun buildPage() {
        window.statusBarColor=Appearance.sidebar; window.navigationBarColor=Appearance.sidebar
        val page=LinearLayout(this).apply { orientation=LinearLayout.VERTICAL; setBackgroundColor(Appearance.panel); fitsSystemWindows=true }
        val header=LinearLayout(this).apply { gravity=Gravity.CENTER_VERTICAL; setPadding(dp(16),dp(8),dp(16),dp(8)); setBackgroundColor(Appearance.raised) }
        header.addView(text("Banana pepper",21,accent).apply { setTypeface(null,Typeface.BOLD) },LinearLayout.LayoutParams(0,-2,1f))
        header.addView(button("Menu",Appearance.control,ink).apply { setOnClickListener { menu(this) } },LinearLayout.LayoutParams(dp(80),dp(48)))
        page.addView(header)
        val navigation=LinearLayout(this).apply { setPadding(dp(12),dp(4),dp(12),dp(4)) }
        for((id,label) in listOf("my" to "My library","global" to "Global library")) {
            navigation.addView(button(label,if(selectedFilter==id)accent else Appearance.control,if(selectedFilter==id)Color.BLACK else ink).apply {
                setOnClickListener { selectedFilter=id; selectedGame=null; settingsTab=null; buildPage() }
            },LinearLayout.LayoutParams(0,dp(48),1f).apply { marginEnd=dp(6) })
        }
        page.addView(navigation)
        val search=EditText(this).apply { hint="Search games"; setSingleLine(); setTextColor(ink); setHintTextColor(muted); setText(query); contentDescription="Search games" }
        search.addTextChangedListener(object:android.text.TextWatcher {
            override fun beforeTextChanged(s:CharSequence?,start:Int,count:Int,after:Int) {}
            override fun onTextChanged(s:CharSequence?,start:Int,before:Int,count:Int) { query=s.toString(); renderCards() }
            override fun afterTextChanged(s:android.text.Editable?) {}
        })
        if(selectedGame==null || resources.configuration.screenWidthDp>=840)page.addView(search)
        val body=LinearLayout(this).apply { orientation=if(resources.configuration.screenWidthDp>=840)LinearLayout.HORIZONTAL else LinearLayout.VERTICAL }
        cards=LinearLayout(this).apply { orientation=LinearLayout.VERTICAL; setPadding(dp(16),dp(8),dp(16),dp(16)) }
        content=LinearLayout(this).apply { orientation=LinearLayout.VERTICAL; setPadding(dp(20),dp(12),dp(20),dp(24)) }
        val library=ScrollView(this).apply { addView(cards) }
        val detail=ScrollView(this).apply { addView(content); isFillViewport=true }
        if(resources.configuration.screenWidthDp>=840) {
            body.addView(library,LinearLayout.LayoutParams(dp(300),-1)); body.addView(detail,LinearLayout.LayoutParams(0,-1,1f))
        } else if(selectedGame==null)body.addView(library) else body.addView(detail)
        page.addView(body,LinearLayout.LayoutParams(-1,0,1f))
        val footer=LinearLayout(this).apply { orientation=LinearLayout.VERTICAL; setPadding(dp(16),dp(8),dp(16),dp(8)); setBackgroundColor(Appearance.raised) }
        status=text(if(busy)"Working…" else "${readyCount()} ready · ${entries.length()} supported profiles",12,muted); footer.addView(status)
        status.setOnClickListener { showLog() }
        progress=ProgressBar(this,null,android.R.attr.progressBarStyleHorizontal).apply { max=100; visibility=if(busy)View.VISIBLE else View.GONE; isIndeterminate=true; progressTintList=android.content.res.ColorStateList.valueOf(accent); indeterminateTintList=android.content.res.ColorStateList.valueOf(accent) }; footer.addView(progress)
        importButton=button("Import game files",accent,Color.BLACK).apply { isEnabled=!busy; setOnClickListener { chooseImport() } }; footer.addView(importButton)
        page.addView(footer)
        setContentView(page)
        renderCards(); renderDetail()
    }
    private fun menu(anchor:View) {
        PopupMenu(this,anchor).apply {
            for(label in listOf("Theme","Refresh library","Export JSON","Session logs"))menu.add(label)
            setOnMenuItemClickListener {
                when(it.title.toString()) {
                    "Theme"->chooseTheme()
                    "Refresh library"->refresh()
                    "Export JSON"->{ exporting=true; startActivityForResult(Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("application/json").putExtra(Intent.EXTRA_TITLE,"arcade-report.json"),3) }
                    "Session logs"->showLog()
                }; true
            }; show()
        }
    }
    private fun chooseTheme() {
        val themes=Appearance.themes
        val rows=LinearLayout(this).apply { orientation=LinearLayout.VERTICAL; setPadding(dp(16),0,dp(16),dp(16)) }
        val dialog=AlertDialog.Builder(this).setTitle("Theme").setView(ScrollView(this).apply { addView(rows) }).setNegativeButton("Close",null).create()
        themes.forEach { theme -> rows.addView(button((if(theme==Appearance.theme(this))"●  " else "○  ")+theme.label,Appearance.control,theme.accent).apply {
            setOnClickListener { prefs.edit().putString("theme",theme.id).apply(); dialog.dismiss(); Appearance.apply(this@MainActivity); buildPage() }
        }) }
        dialog.show()
    }
    override fun onResume() { super.onResume(); if(::cards.isInitialized && !busy)refresh() }
    override fun onConfigurationChanged(config:android.content.res.Configuration) { super.onConfigurationChanged(config); buildPage() }
    override fun onSaveInstanceState(out:Bundle) {
        super.onSaveInstanceState(out); out.putString("import",pendingImport); out.putString("game",selectedGame)
        out.putString("tab",settingsTab); out.putString("filter",selectedFilter); out.putString("query",query); out.putBoolean("exporting",exporting)
    }
    @Deprecated("Platform back callback") override fun onBackPressed() {
        if(settingsTab!=null) { settingsTab=null; renderDetail() }
        else if(selectedGame!=null) { selectedGame=null; buildPage() } else super.onBackPressed()
    }
    private fun refresh() {
        if(busy)return
        busy=true; importButton.isEnabled=false
        worker.execute {
            try {
                val result=RustBackend.catalog(this)
                RustBackend.migrateSound(this,result)
                handler.post { if(!isDestroyed) {
                    busy=false; entries=result
                    // Existing installs retain their imported games in My library.
                    if(!prefs.contains("added"))prefs.edit().putStringSet("added",(0 until entries.length()).map { entries.getJSONObject(it) }.filter { it.getBoolean("found") }.map { it.getString("id") }.toSet()).apply()
                    renderCards(); renderDetail(); status.text="${readyCount()} ready · ${entries.length()} supported profiles"; importButton.isEnabled=true
                } }
            } catch(e:Throwable) { handler.post { busy=false; if(!isDestroyed) { importButton.isEnabled=true; status.text="Library unavailable"; alert(e.message?:e.toString()) } } }
        }
    }
    private fun readyCount()=(0 until entries.length()).count { entries.getJSONObject(it).getBoolean("ready") }
    private fun games()=(0 until entries.length()).map { entries.getJSONObject(it) }
    private fun membership(game:JSONObject,include:Boolean) {
        val collection=added(); if(include)collection.add(game.getString("id")) else collection.remove(game.getString("id"))
        prefs.edit().putStringSet("added",collection).apply(); renderCards(); renderDetail()
    }
    private fun renderCards() {
        cards.removeAllViews()
        val visible=games().filter { (selectedFilter=="global" || it.getString("id") in added()) && it.getString("title").contains(query,true) }
        cards.addView(text("${visible.size} games",12,muted))
        if(visible.isEmpty()) {
            cards.addView(text(if(query.isNotEmpty())"No matching games." else "Your library is empty. Add games from the global library to build your collection.",16,ink))
            if(selectedFilter=="my")cards.addView(button("Browse global library",Appearance.control,ink).apply { setOnClickListener { selectedFilter="global"; buildPage() } })
        }
        for(game in visible) {
            val card=LinearLayout(this).apply { orientation=LinearLayout.VERTICAL; setPadding(dp(16),dp(16),dp(16),dp(16)); background=background(Appearance.raised,6) }
            cards.addView(card,LinearLayout.LayoutParams(-1,-2).apply { topMargin=dp(12) })
            card.addView(text(game.getString("title"),19,if(game.getString("id")==selectedGame)accent else ink).apply { setTypeface(null,Typeface.BOLD) })
            card.addView(text(if(!game.getBoolean("android"))"Android unavailable" else if(game.getBoolean("ready"))"Ready to play" else if(game.getBoolean("found"))"Files found · runtime needed" else "Game files needed",13,muted))
            card.addView(button("Open game",Appearance.control,ink).apply { setOnClickListener { selectedGame=game.getString("id"); settingsTab=null; buildPage() } })
        }
    }
    private fun renderDetail() {
        content.removeAllViews()
        val game=games().firstOrNull { it.getString("id")==selectedGame }
        if(game==null) { content.addView(text("Your arcade. Anywhere.",24,accent)); content.addView(text("Select a game to see compatibility, game files and settings.",16,ink)); return }
        if(settingsTab!=null) { loadSettings(game); return }
        content.addView(button("‹ Library",Appearance.control,ink).apply { setOnClickListener { selectedGame=null; buildPage() } })
        content.addView(text(game.getString("title"),26,ink).apply { setTypeface(null,Typeface.BOLD); setPadding(0,dp(20),0,dp(8)) })
        content.addView(text(game.getString("status"),14,accent))
        content.addView(text(if(!game.getBoolean("android"))"This title has no Android execution backend." else if(game.getBoolean("verified"))"Verified on Android" else "Experimental · Android compatibility varies by build",13,muted))
        if(game.getString("id") !in added()) {
            content.addView(text("Add this game to My library, then choose your own game folder or ZArchive in Settings. Game files are not included.",16,ink).apply { setPadding(0,dp(18),0,0) })
            content.addView(button("Add to My library",accent,Color.BLACK).apply { setOnClickListener { membership(game,true) } })
        } else {
            content.addView(button(if(game.getBoolean("ready"))"Play game" else "Set game files…",accent,Color.BLACK).apply {
                isEnabled=!busy && game.getBoolean("android")
                setOnClickListener { if(game.getBoolean("ready"))play(game) else { settingsTab="Game files"; renderDetail() } }
            })
            content.addView(button("Settings",Appearance.control,ink).apply { isEnabled=!busy; setOnClickListener { settingsTab="Game files"; renderDetail() } })
            content.addView(button("Remove from My library",Appearance.control,ink).apply { setOnClickListener { membership(game,false) } })
        }
        val notes=game.optJSONArray("notes")?:JSONArray()
        val missing=game.getJSONArray("missing")
        if(game.getBoolean("found"))content.addView(button("Executable details",Appearance.control,ink).apply { setOnClickListener { inspect(game) } })
        content.addView(button("Compatibility notes",Appearance.control,ink).apply { setOnClickListener {
            alert(buildString {
                append(game.getString("status")); append("\n\nExecutable: "+game.optString("executable","Unavailable"))
                if(game.getBoolean("found"))append("\nSource: "+game.getString("source"))
                for(i in 0 until notes.length())append("\n\n"+notes.getString(i))
                if(missing.length()>0)append("\n\nMissing runtime components:\n"+(0 until missing.length()).joinToString("\n") { missing.getString(it) })
            })
        } })
    }
    private fun inspect(game:JSONObject) {
        worker.execute {
            try {
                val report=RustBackend.call("inspect",JSONObject().put("id",game.getString("id")).put("source",game.getString("source"))) as JSONObject
                val binary=report.optJSONObject("binary")
                val message=if(binary==null)report.optString("error","Executable unavailable") else buildString {
                    append("${binary.getString("format")} / ${binary.getInt("bits")}-bit")
                    append("\nMachine: ${binary.getInt("machine")}\nEntry address: 0x${java.lang.Long.toHexString(binary.getLong("entry"))}")
                    append("\nInterpreter: ${binary.optString("interpreter","Windows runtime")}\nSections: ${binary.getInt("section_count")}")
                    val libraries=binary.getJSONArray("libraries")
                    append("\n\nImported libraries (${libraries.length()})")
                    for(i in 0 until libraries.length())append("\n"+libraries.getString(i))
                    val paths=binary.getJSONArray("search_paths")
                    for(i in 0 until paths.length())append("\nSearch path: "+paths.getString(i))
                }
                handler.post { alert(message) }
            } catch(e:Exception) { handler.post { alert(e.message?:e.toString()) } }
        }
    }
    private fun loadSettings(game:JSONObject,change:JSONObject=JSONObject()) {
        val id=game.getString("id"); val tab=settingsTab
        content.removeAllViews(); content.addView(text("Loading settings…",16,muted))
        worker.execute {
            try {
                val result=RustBackend.call("settings",change.put("files",filesDir.path).put("id",id)) as JSONObject
                val updated=if(change.optString("reset")=="controls")RustBackend.catalog(this) else null
                handler.post { if(!isDestroyed) {
                    if(updated!=null) { entries=updated; renderCards() }
                    if(selectedGame==id && settingsTab==tab)renderSettings(game,result)
                } }
            } catch(e:Exception) { handler.post { if(!isDestroyed && selectedGame==id && settingsTab==tab) {
                content.removeAllViews(); content.addView(text(e.message?:e.toString(),16,ink))
                content.addView(button("Back to game",Appearance.control,ink).apply { setOnClickListener { settingsTab=null; renderDetail() } })
            } } }
        }
    }
    private fun renderSettings(game:JSONObject,data:JSONObject) {
        content.removeAllViews()
        content.addView(button("‹ "+game.getString("title"),Appearance.control,ink).apply { setOnClickListener { settingsTab=null; renderDetail() } })
        content.addView(text("Settings",26,ink).apply { setPadding(0,dp(18),0,dp(12)) })
        val profile=data.optJSONObject("profile")
        val labels=listOf("Game files")+(if(data.getJSONArray("controls").length()>0)listOf("Controls") else emptyList())+(if(profile!=null)listOf("Graphics","Audio") else emptyList())
        // Wrap tabs on phones so the current section never disappears offscreen.
        val columns=if(resources.configuration.screenWidthDp<600)2 else 4
        for(group in labels.chunked(columns)) {
            val tabs=LinearLayout(this)
            for(tab in group)tabs.addView(button(tab,if(settingsTab==tab)accent else Appearance.control,if(settingsTab==tab)Color.BLACK else ink).apply {
                setOnClickListener { settingsTab=tab; renderSettings(game,data) }
            },LinearLayout.LayoutParams(0,dp(48),1f).apply { marginEnd=dp(8); topMargin=dp(8) })
            content.addView(tabs)
        }
        fun save(key:String,value:String) { loadSettings(game,JSONObject().put("key",key).put("value",value)) }
        fun choice(label:String,key:String,current:String,values:List<Pair<String,String>>) {
            val selected=values.firstOrNull { it.first==current }?.second?:current
            content.addView(button("$label: $selected",Appearance.control,ink).apply { setOnClickListener {
                AlertDialog.Builder(this@MainActivity).setTitle(label).setSingleChoiceItems(values.map { it.second }.toTypedArray(),values.indexOfFirst { it.first==current }) { dialog,index -> dialog.dismiss(); save(key,values[index].first) }.setNegativeButton("Cancel",null).show()
            } })
        }
        fun choices(array:JSONArray)=(0 until array.length()).map { array.getJSONObject(it).let { v -> v.getString("id") to v.getString("label") } }
        when(settingsTab) {
            "Game files"->{
                content.addView(text(if(game.getBoolean("found"))game.getString("source") else "Choose the folder containing your game executable, or an existing ZArchive.",16,ink).apply { setPadding(0,dp(20),0,0); setTextIsSelectable(true) })
                content.addView(button("Import game files…",accent,Color.BLACK).apply { isEnabled=!busy && game.getBoolean("android"); setOnClickListener { pickSource(game.getString("id")) } })
                content.addView(text("Files are copied into app storage. Original files stay untouched. Importing an archive keeps it as an archive.",14,muted))
            }
            "Controls"->{
                content.addView(Switch(this).apply {
                    text="Show on-screen controls"; setTextColor(ink)
                    isChecked=ScreenControls.visible(this@MainActivity,game.getString("id"))
                    setOnCheckedChangeListener { _,checked->ScreenControls.save(this@MainActivity,game.getString("id"),checked) }
                })
                if(profile!=null && !profile.isNull("stick_aim")) {
                    choice("Stick aim","p1_aim",profile.getString("stick_aim"),choices(profile.getJSONArray("aim_modes")))
                    val sensitivityLabel=text("Aim sensitivity: "+profile.getInt("aim_sensitivity")+"%",16,ink)
                    content.addView(sensitivityLabel)
                    content.addView(SeekBar(this).apply {
                        min=profile.getInt("sensitivity_min"); max=profile.getInt("sensitivity_max"); progress=profile.getInt("aim_sensitivity")
                        contentDescription="Controller aim sensitivity percent"
                        thumbTintList=android.content.res.ColorStateList.valueOf(accent); progressTintList=android.content.res.ColorStateList.valueOf(accent)
                        setOnSeekBarChangeListener(object:SeekBar.OnSeekBarChangeListener {
                            override fun onProgressChanged(bar:SeekBar?,value:Int,fromUser:Boolean) { sensitivityLabel.text="Aim sensitivity: $value%" }
                            override fun onStartTrackingTouch(bar:SeekBar?) {}
                            override fun onStopTrackingTouch(bar:SeekBar?) { save("p1_aim_sensitivity",progress.toString()) }
                        })
                        setOnKeyListener { _,code,event ->
                            if(event.action==KeyEvent.ACTION_UP && code in listOf(KeyEvent.KEYCODE_DPAD_LEFT,KeyEvent.KEYCODE_DPAD_RIGHT))save("p1_aim_sensitivity",progress.toString())
                            false
                        }
                    })
                    content.addView(text("Lower sensitivity slows crosshair travel and its return to center. 100% is the default. Changes apply next launch.",14,muted))
                    content.addView(text("Return to center follows the stick position and centers when released. Cursor aim moves the crosshair and leaves it where you stop.",14,muted))
                }
                content.addView(text("Android gamepads use the bindings below for player one. Touch aim and cabinet buttons also work. Press Android Back or the controller Menu button for the game menu.",14,muted).apply { setPadding(0,dp(16),0,dp(8)) })
                content.addView(text(data.optString("control_note",""),14,muted))
                val controls=data.getJSONArray("controls")
                for(i in 0 until controls.length()) {
                    val action=controls.getJSONObject(i)
                    content.addView(button(action.getString("label")+": "+action.getString("value"),Appearance.control,ink).apply { setOnClickListener { captureBinding(game,action,data.getJSONArray("pad_buttons")) } })
                }
                if(controls.length()>0)content.addView(button("Reset controls",Appearance.control,ink).apply { setOnClickListener { confirmReset(game,"controls") } })
            }
            "Graphics"->if(profile!=null) {
                val resolutions=profile.getJSONArray("resolutions"); val sizes=(0 until resolutions.length()).map { resolutions.getString(it) }.toMutableList()
                if(profile.getString("resolution") !in sizes)sizes.add(profile.getString("resolution"))
                choice("Resolution","resolution",profile.getString("resolution"),sizes.map { it to it })
                content.addView(text(profile.getString("resolution_note"),14,muted))
                content.addView(text("Android fits the game inside the landscape play surface.",14,muted))
                choice("VSync","vsync",profile.getString("vsync"),choices(profile.getJSONArray("vsyncs")))
                choice("Renderer","renderer",profile.getString("renderer"),choices(profile.getJSONArray("renderers")))
                if(!profile.isNull("crosshair")) {
                    content.addView(text("Crosshair",19,ink).apply { setPadding(0,dp(18),0,dp(8)) })
                    val styles=profile.getJSONArray("crosshairs")
                    for(start in 0 until styles.length() step 2) {
                        val row=LinearLayout(this)
                        for(index in start until minOf(start+2,styles.length())) {
                            val style=styles.getJSONObject(index)
                            val tile=LinearLayout(this).apply {
                                orientation=LinearLayout.VERTICAL; gravity=Gravity.CENTER; setPadding(dp(8),dp(8),dp(8),dp(8))
                                background=background(Appearance.raised,6).apply { if(profile.getString("crosshair")==style.getString("id"))setStroke(dp(2),accent) }
                            }
                            val bytes=style.optJSONArray("png")
                            if(bytes!=null) {
                                val png=ByteArray(bytes.length()) { bytes.getInt(it).toByte() }
                                tile.addView(ImageView(this).apply { setImageBitmap(android.graphics.BitmapFactory.decodeByteArray(png,0,png.size)); scaleType=ImageView.ScaleType.FIT_CENTER; contentDescription=style.getString("label") },LinearLayout.LayoutParams(-1,dp(72)))
                            } else tile.addView(text("—",32,muted).apply { gravity=Gravity.CENTER },LinearLayout.LayoutParams(-1,dp(72)))
                            tile.addView(button(style.getString("label"),Appearance.control,ink).apply { setOnClickListener { save("crosshair",style.getString("id")) } })
                            row.addView(tile,LinearLayout.LayoutParams(0,-2,1f).apply { marginEnd=dp(8); bottomMargin=dp(8) })
                        }
                        content.addView(row)
                    }
                    val sizeLabel=text("Crosshair size: "+profile.getInt("crosshair_size")+"%",16,ink)
                    content.addView(sizeLabel)
                    content.addView(SeekBar(this).apply {
                        min=profile.getInt("size_min"); max=profile.getInt("size_max"); progress=profile.getInt("crosshair_size"); contentDescription="Crosshair size percent"
                        thumbTintList=android.content.res.ColorStateList.valueOf(accent); progressTintList=android.content.res.ColorStateList.valueOf(accent)
                        setOnSeekBarChangeListener(object:SeekBar.OnSeekBarChangeListener {
                            override fun onProgressChanged(bar:SeekBar?,value:Int,fromUser:Boolean) { sizeLabel.text="Crosshair size: $value%" }
                            override fun onStartTrackingTouch(bar:SeekBar?) {}
                            override fun onStopTrackingTouch(bar:SeekBar?) { save("crosshair_size",progress.toString()) }
                        })
                    })
                }
            }
            "Audio"->if(profile!=null) {
                content.addView(Switch(this).apply {
                    text="Game sound"; setTextColor(ink); minHeight=dp(56); isChecked=profile.getBoolean("audio")
                    val colors=android.content.res.ColorStateList(arrayOf(intArrayOf(android.R.attr.state_checked),intArrayOf()),intArrayOf(accent,muted))
                    thumbTintList=colors; trackTintList=colors
                    setOnCheckedChangeListener { _,checked -> save("audio",checked.toString()) }
                })
                content.addView(text("Uses Android’s media output. Choose output device and volume with Android’s sound controls.",14,muted))
            }
        }
        if(settingsTab in listOf("Graphics","Audio"))content.addView(button("Reset graphics & audio",Appearance.control,ink).apply { setOnClickListener { confirmReset(game,"settings") } })
        content.addView(text("Changes save automatically and apply next time the game starts.",12,muted).apply { setPadding(0,dp(20),0,0) })
    }
    private fun confirmReset(game:JSONObject,kind:String) {
        AlertDialog.Builder(this).setMessage("Reset ${if(kind=="controls")"controls" else "graphics and audio"} to defaults?").setPositiveButton("Reset") { _,_->loadSettings(game,JSONObject().put("reset",kind)) }.setNegativeButton("Cancel",null).show()
    }
    private fun captureBinding(game:JSONObject,action:JSONObject,buttons:JSONArray) {
        BindingCaptureDialog(this,action,buttons,{ name,dialog ->
            // Replace the same device type while keeping the other type usable.
            val pad=name.startsWith("Pad")
            val retained=action.getString("value").split(',').map { it.trim() }.filter { it.isNotEmpty() && it.startsWith("Pad")!=pad }
            val value=(retained+name).joinToString(", ")
            worker.execute {
                try {
                    RustBackend.call("settings",JSONObject().put("files",filesDir.path).put("id",game.getString("id")).put("binding",action.getString("id")).put("value",value))
                    val updated=RustBackend.catalog(this@MainActivity)
                    handler.post { if(!isDestroyed) { entries=updated; renderCards(); dialog.saved(null); loadSettings(game) } }
                } catch(e:Exception) { handler.post { if(!isDestroyed)dialog.saved(e.message?:e.toString()) } }
            }
        },{ editBinding(game,action) }).show()
    }
    private fun editBinding(game:JSONObject,action:JSONObject) {
        val input=EditText(this).apply { setText(action.getString("value")); setTextColor(ink); setSingleLine(); hint="Enter, Space, F1…"; contentDescription="Keys for "+action.getString("label") }
        val dialog=AlertDialog.Builder(this).setTitle(action.getString("label")).setMessage("Key names, separated by commas. Escape is reserved for exiting. Existing controller bindings can be retained.").setView(input).setPositiveButton("Save",null).setNegativeButton("Cancel",null).create()
        dialog.setOnShowListener { dialog.getButton(AlertDialog.BUTTON_POSITIVE).setOnClickListener {
            // Keep validation errors beside the field, without losing the edit.
            val value=input.text.toString()
            dialog.getButton(AlertDialog.BUTTON_POSITIVE).isEnabled=false
            worker.execute {
                try {
                    RustBackend.call("settings",JSONObject().put("files",filesDir.path).put("id",game.getString("id")).put("binding",action.getString("id")).put("value",value))
                    val updated=RustBackend.catalog(this@MainActivity)
                    handler.post { if(!isDestroyed) { entries=updated; renderCards(); dialog.dismiss(); loadSettings(game) } }
                } catch(e:Exception) { handler.post { if(!isDestroyed) { input.error=e.message; dialog.getButton(AlertDialog.BUTTON_POSITIVE).isEnabled=true } } }
            }
        } }
        dialog.show()
    }
    private fun chooseImport() {
        val games=games().filter { it.getBoolean("android") }
        AlertDialog.Builder(this).setTitle("Which game are you importing?").setItems(games.map { it.getString("title") }.toTypedArray()) { _,which -> pickSource(games[which].getString("id")) }.show()
    }
    private fun pickSource(id:String) {
        if(busy)return
        AlertDialog.Builder(this).setTitle("Import from").setItems(arrayOf("Game folder","ZAR archive (.zar)")) { _,which ->
            if(which==0)pickFolder(id) else pickArchive(id)
        }.show()
    }
    private fun pickFolder(id:String) {
        if(busy)return
        pendingImport=id
        startActivityForResult(Intent(Intent.ACTION_OPEN_DOCUMENT_TREE).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION),1)
    }
    /** ZAR has no registered MIME type, so any openable file is offered and the name is checked. */
    private fun pickArchive(id:String) {
        if(busy)return
        pendingImport=id
        startActivityForResult(Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*")
            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION),2)
    }
    @Deprecated("Platform activity result for SDK-only build")
    override fun onActivityResult(request:Int,result:Int,data:Intent?) {
        super.onActivityResult(request,result,data)
        if(result!=RESULT_OK)return
        val tree=data?.data ?: return
        if(request==3 && exporting) {
            exporting=false
            val report=entries.toString(2)
            task("Exporting library report…", { contentResolver.openOutputStream(tree)?.use { it.write(report.toByteArray(Charsets.UTF_8)) }?:error("Cannot write report") })
            return
        }
        val id=pendingImport ?: return
        if(request==2) { importArchive(tree,id); return }
        if(request!=1)return
        task("Importing your files…", {
            val parent=File(filesDir,"games").apply { mkdirs() }
            val staging=File(parent,"$id.importing")
            RuntimeInstaller.deleteTree(staging); staging.mkdirs()
            try {
                importTree(tree,DocumentsContract.getTreeDocumentId(tree),staging,0)
                val inspected=RustBackend.call("catalog",JSONObject().put("files",filesDir.path).put("roots",JSONArray().put(staging.path))) as JSONArray
                val identified=(0 until inspected.length()).map { inspected.getJSONObject(it) }.first { it.getString("id")==id }
                check(identified.getBoolean("found")) { "This folder does not contain a recognized build of the selected game. Your previous import was kept." }
                val relative=File(identified.getString("source")).relativeTo(staging)
                val dest=File(parent,id); val previous=File(parent,"$id.previous")
                RuntimeInstaller.deleteTree(previous)
                if(dest.exists())check(dest.renameTo(previous)) { "Cannot keep previous import" }
                if(!staging.renameTo(dest)) { previous.renameTo(dest); error("Cannot activate import") }
                RuntimeInstaller.deleteTree(previous)
                File(parent,"$id.zar").delete()
                RustBackend.saveSource(this,id,File(dest,relative.path).path)
                rememberImport(id)
            } catch(e:Exception) { RuntimeInstaller.deleteTree(staging); throw e }
        })
    }
    /** Copy one archive into private storage. It is staged outside the scanned
     *  library, so a partial copy is never offered as a game, and it replaces the
     *  game's previous folder or archive only once it is recognized. */
    private fun importArchive(uri:Uri,id:String) {
        var name=""; var size=-1L
        contentResolver.query(uri,arrayOf(OpenableColumns.DISPLAY_NAME,OpenableColumns.SIZE),null,null,null)?.use { c ->
            if(c.moveToFirst()) { name=c.getString(0)?:""; if(!c.isNull(1))size=c.getLong(1) }
        }
        val extension=name.substringAfterLast('.',"").lowercase()
        if(extension !in setOf("zar","zarchive","wua")) { alert("Choose a .zar archive. \"$name\" is not one."); return }
        task("Importing $name…", {
            val staging=File(filesDir,"import").apply { RuntimeInstaller.deleteTree(this); mkdirs() }
            val parent=File(filesDir,"games").apply { mkdirs() }
            if(size>0)check(staging.usableSpace>size+(256L shl 20)) { "Not enough free space to import $name (${size shr 20} MB)." }
            val staged=File(staging,"$id.$extension")
            try {
                contentResolver.openInputStream(uri).use { input ->
                    check(input!=null) { "Cannot read $name" }
                    staged.outputStream().use { output ->
                        val buffer=ByteArray(1 shl 20); var copied=0L; var shown=-1L
                        while(true) {
                            val n=input.read(buffer); if(n<0)break
                            output.write(buffer,0,n); copied+=n
                            if(copied shr 23!=shown) {
                                shown=copied shr 23
                                val pct=if(size>0)(copied*100/size).toInt() else -1; val mb=copied shr 20
                                handler.post { progress.isIndeterminate=pct<0; if(pct>=0)progress.progress=pct; status.text="Importing $name… $mb MB" }
                            }
                        }
                    }
                }
                val inspected=RustBackend.call("catalog",JSONObject().put("files",filesDir.path).put("roots",JSONArray().put(staged.path))) as JSONArray
                val identified=(0 until inspected.length()).map { inspected.getJSONObject(it) }.first { it.getString("id")==id }
                check(identified.getBoolean("found")) { "$name does not contain a recognized build of the selected game. Your previous import was kept." }
                val dest=File(parent,"$id.$extension")
                check(staged.renameTo(dest)) { "Cannot activate import" }
                for(old in listOf("zar","zarchive","wua"))if(old!=extension)File(parent,"$id.$old").delete()
                RuntimeInstaller.deleteTree(File(parent,id))
                RustBackend.saveSource(this,id,dest.path)
                rememberImport(id)
            } finally { RuntimeInstaller.deleteTree(staging) }
        })
    }
    private fun importTree(tree:Uri,id:String,dest:File,depth:Int) {
        check(depth<64) { "The selected folder is too deeply nested" }
        val uri=DocumentsContract.buildChildDocumentsUriUsingTree(tree,id)
        contentResolver.query(uri,arrayOf("document_id","_display_name","mime_type"),null,null,null).use { cursor ->
            check(cursor!=null) { "Cannot read selected folder" }
            while(cursor.moveToNext()) {
                val child=cursor.getString(0); val name=cursor.getString(1); val mime=cursor.getString(2)
                check(name.isNotEmpty() && name!="." && name!=".." && '/' !in name && '\u0000' !in name) { "Invalid file name" }
                val target=File(dest,name)
                if(mime==DocumentsContract.Document.MIME_TYPE_DIR) { target.mkdirs(); importTree(tree,child,target,depth+1) }
                else {
                    contentResolver.openInputStream(DocumentsContract.buildDocumentUriUsingTree(tree,child)).use { input ->
                        check(input!=null) { "Cannot read $name" }
                        target.outputStream().use { input.copyTo(it,131072) }
                    }
                }
            }
        }
    }
    private fun rememberImport(id:String) {
        val collection=added(); collection.add(id); prefs.edit().putStringSet("added",collection).apply()
    }
    private fun play(game:JSONObject) {
        if(busy)return
        startActivity(Intent(this,GameActivity::class.java).putExtra("game",game.toString()))
    }
    private fun task(message:String,work:()->Unit) {
        if(busy)return
        busy=true; importButton.isEnabled=false; progress.visibility=View.VISIBLE; progress.isIndeterminate=true; status.text=message
        worker.execute {
            var failure:String?=null
            try { work() } catch(e:Exception) { android.util.Log.e("BananaRuntime",message,e); failure=e.message?:e.toString() }
            handler.post { if(!isDestroyed) { busy=false; progress.visibility=View.GONE; importButton.isEnabled=true; failure?.let { alert(it) }; refresh() } }
        }
    }
    private fun showLog() {
        val run=getSharedPreferences("runtime",MODE_PRIVATE).getString("last_run",null)?.let { File(it) } ?: Paths.run(this)
        alert(listOf("session.log","game.log","xvfb.log").joinToString("\n\n") { "$it\n${tail(File(run,it),35)}" })
    }
    private fun alert(message:String) { if(!isFinishing && !isDestroyed)AlertDialog.Builder(this).setMessage(message).setPositiveButton("OK",null).show() }
    override fun onDestroy() { handler.removeCallbacksAndMessages(null); worker.shutdown(); super.onDestroy() }
    private fun dp(v:Int)=(v*resources.displayMetrics.density).toInt()
    private fun text(value:String,size:Int,color:Int)=TextView(this).apply { text=value; textSize=size.toFloat(); setTextColor(color) }
    private fun background(color:Int,radius:Int)=GradientDrawable().apply { setColor(color); cornerRadius=dp(radius).toFloat() }
    private fun button(label:String,color:Int,textColor:Int)=Button(this).apply {
        text=label; isAllCaps=false; textSize=14f; setTextColor(textColor); background=android.graphics.drawable.RippleDrawable(android.content.res.ColorStateList.valueOf(0x33ffffff),background(color,6),null); stateListAnimator=null
        minHeight=dp(48); setPadding(dp(12),dp(8),dp(12),dp(8)); gravity=Gravity.CENTER; isSingleLine=false
        layoutParams=LinearLayout.LayoutParams(-1,-2).apply { topMargin=dp(12) }
    }
}

fun tail(file:File,lines:Int):String = try {
    java.io.RandomAccessFile(file,"r").use { f ->
        f.seek(maxOf(0,f.length()-24576)); val data=ByteArray((f.length()-f.filePointer).toInt()); f.readFully(data)
        data.toString(Charsets.UTF_8).lines().takeLast(lines).joinToString("\n")
    }
} catch(_:Exception) { "No log yet" }
