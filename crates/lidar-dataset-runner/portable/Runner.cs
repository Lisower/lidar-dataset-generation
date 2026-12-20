// Offline Windows front end. All generation, validation and statistics stay in Rust.
using System;
using System.IO;
using System.Text;
using System.Linq;
using System.Drawing;
using System.Diagnostics;
using System.Windows.Forms;
using System.Collections.Generic;
using System.Web.Script.Serialization;
using Map = System.Collections.Generic.Dictionary<string,object>;

class Runner : Form {
    readonly JavaScriptSerializer json = new JavaScriptSerializer();
    readonly string engine = Path.Combine(Application.StartupPath,"bin","lidar-batch.exe");
    string presets = Path.Combine(Application.StartupPath,"presets");
    string output = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.MyDocuments),"lidar-datasets");
    readonly Color ink = Color.FromArgb(23,41,55), teal = Color.FromArgb(0,119,110);
    Panel settings, report;
    Label state, metric, destination, presetPath;
    ProgressBar progress;
    Button launch;
    CheckBox rays, automatic, fitted;
    readonly Dictionary<string,NumericUpDown> fields = new Dictionary<string,NumericUpDown>();
    readonly Dictionary<string,NumericUpDown> weights = new Dictionary<string,NumericUpDown>();
    readonly Dictionary<string,NumericUpDown> shots = new Dictionary<string,NumericUpDown>();
    Dictionary<string,string> names;
    Process job;
    Panel list;
    bool cancelled;
    int expected;

    T Put<T>(Control parent,T c,int x,int y,int w,int h) where T:Control {
        c.SetBounds(x,y,w,h);
        parent.Controls.Add(c);
        return c;
    }
    Label TextAt(Control parent,string text,int x,int y,int w,int size=10,bool bold=false){
        return Put(parent,new Label {Text=text,AutoEllipsis=true,TextAlign=ContentAlignment.MiddleLeft,
            Font=new Font("Segoe UI",size,bold?FontStyle.Bold:FontStyle.Regular)},x,y,w,size+19);
    }
    Button ActionAt(Control parent,string text,int x,int y,int w,EventHandler action){
        var b=Put(parent,new Button{Text=text,FlatStyle=FlatStyle.Flat,BackColor=teal,ForeColor=Color.White,Cursor=Cursors.Hand},x,y,w,34);
        b.FlatAppearance.BorderSize=0;
        b.Click+=action;
        return b;
    }
    NumericUpDown Number(Control panel,string title,int x,int y,int width,decimal value,int max,int digits=0,decimal min=0){
        TextAt(panel,title,x,y,width-86);
        var n=Put(panel,new NumericUpDown{Minimum=min,Maximum=max,DecimalPlaces=digits,Increment=digits>0?0.1M:1,Value=value,BorderStyle=BorderStyle.FixedSingle},x+width-86,y+3,86,26);
        n.ValueChanged+=delegate{UpdatePlan();};
        return n;
    }
    void Field(string key,string title,int i,decimal value,int max,int digits=0,decimal min=0){
        fields[key]=Number(settings,title,16+260*(i%2),266+34*(i/2),245,value,max,digits,min);
    }
    CheckBox Toggle(string name,int x,int width){
        return Put(settings,new CheckBox{Text=name,Checked=true},x,672,width,30);
    }
    void Choose(bool input){
        using(var dialog=new FolderBrowserDialog{SelectedPath=input?presets:output,Description=input?"Папка с каталогом terrains":"Папка для новых датасетов"}){
            if(dialog.ShowDialog()!=DialogResult.OK)return;
            if(input)LoadCatalog(dialog.SelectedPath);
            else {output=dialog.SelectedPath;destination.Text=output;}
        }
    }
    Process Worker(string root,string args){
        var start=new ProcessStartInfo(engine,"\""+root.TrimEnd('\\')+"\" "+args){
            UseShellExecute=false,CreateNoWindow=true,RedirectStandardInput=true,RedirectStandardOutput=true,RedirectStandardError=true,
            StandardOutputEncoding=Encoding.UTF8,StandardErrorEncoding=Encoding.UTF8};
        return new Process{StartInfo=start};
    }
    void LoadCatalog(string path){
        try{
            using(var p=Worker(path,"--catalog")){
                p.Start();
                var catalog=json.Deserialize<Dictionary<string,string>>(p.StandardOutput.ReadToEnd());
                p.WaitForExit();
                if(p.ExitCode!=0||catalog==null||catalog.Count==0)throw new Exception("Нет пресетов terrains в указанной папке.");
                names=catalog;
            }
            presets=path;presetPath.Text=path;
            while(list.Controls.Count>0)list.Controls[0].Dispose();weights.Clear();
            int i=0;
            foreach(var entry in names.OrderByDescending(pair=>pair.Key=="open-field")){
                weights[entry.Key]=Number(list,entry.Value,4,32*i++,472,entry.Key=="open-field"?1:0,1000000);
            }
            if(weights.Values.All(n=>n.Value==0))weights.Values.First().Value=1;
            UpdatePlan();
        }catch(Exception ex){state.Text=ex.Message;}
    }
    void UpdatePlan(){
        if(job!=null||launch==null||!fields.ContainsKey("terrains"))return;
        int n=(int)fields["terrains"].Value, per=shots.Values.Sum(f=>(int)f.Value);
        int validation=(int)Math.Round(n*fields["validation"].Value/100,MidpointRounding.AwayFromZero);
        if(fields["validation"].Value>0)validation=Math.Max(1,Math.Min(n-1,validation));
        expected=n*per;
        state.Text=String.Format("{0:N0} снимков   /   обучение {1:N0}   /   проверка {2:N0}",expected,(n-validation)*per,validation*per);
        launch.Enabled=expected>0&&weights.Values.Any(f=>f.Value>0)&&n>validation;
        if(n==validation)state.Text="Для одной территории задайте 0 % проверки";
        if(!weights.Values.Any(f=>f.Value>0))state.Text="Укажите положительный вес хотя бы одного пресета";
    }
    Map studio;
    void ImportStudio(){
        using(var box=new OpenFileDialog{Filter="LiDAR Studio|*.json",InitialDirectory=Path.Combine(Application.StartupPath,"Studio")}){
            if(box.ShowDialog()!=DialogResult.OK)return;
            try{ApplyStudio(box.FileName);}
            catch(Exception e){MessageBox.Show(this,"Ошибка импорта Studio. "+e.Message);}
        }
    }
    void ApplyStudio(string path){
                var data=json.Deserialize<Map>(File.ReadAllText(path));
                var route=(Map)data["studio"];
                var choices=(Map)data["weights"];
                if(!choices.Keys.All(weights.ContainsKey)||!route.ContainsKey("poses"))throw new Exception("Нужны пресеты, использованные в Studio");
                var values=fields.ToDictionary(f=>f.Key,f=>data[f.Key]==null?f.Value.Value:Convert.ToDecimal(data[f.Key])*(new[]{"validation","noise","transmission"}.Contains(f.Key)?100:1));
                if(values.Any(v=>v.Value<fields[v.Key].Minimum||v.Value>fields[v.Key].Maximum))throw new Exception("Значения вне диапазона");
                studio=route;
                foreach(var v in values)fields[v.Key].Value=v.Value;
                foreach(var w in weights)w.Value.Value=choices.ContainsKey(w.Key)?1:0;
                foreach(var item in shots)item.Value.Value=item.Key=="studio"?1:0;
                shots["studio"].Enabled=true;
                automatic.Checked=data["density"]!=null;
                rays.Checked=(bool)data["rays"];
                fitted.Checked=(bool)data["auto_fov"];
                UpdatePlan();
    }
    string Plan(){
        var data=new Map();
        foreach(var f in fields)data[f.Key]=f.Value.Value;
        foreach(var key in new[]{"seed","terrains","frames","budget","vfov","hfov"})data[key]=(int)fields[key].Value;
        foreach(var key in new[]{"validation","noise","transmission"})data[key]=fields[key].Value/100;
        if(studio!=null)data["studio"]=studio;
        data["weights"]=weights.ToDictionary(k=>k.Key,k=>(int)k.Value.Value);
        data["shots"]=shots.SelectMany(k=>Enumerable.Repeat(k.Key,(int)k.Value.Value)).ToArray();
        data["rays"]=rays.Checked;data["auto_fov"]=fitted.Checked;
        if(!automatic.Checked)data["density"]=null;
        return json.Serialize(data);
    }
    void Render(string line){
        var s=json.Deserialize<Map>(line);
        cancelled=(bool)s["cancelled"];
        progress.Value=Math.Min(expected,Convert.ToInt32(s["scans"]));
        state.Text=String.Format("Снимки   {0} / {1}      •      Территории   {2}",s["scans"],expected,s["terrains"]);
        metric.Text=String.Format("{0:N0} точек     {1:F1} МиБ     {2:F1} с",s["points"],Convert.ToDouble(s["bytes"])/1048576,Convert.ToDouble(s["elapsed_ms"])/1000);
        var labels=new Dictionary<string,string>{{"presets","Пресеты"},{"classes","Классы точек"},{"objects","Объекты"},{"splits","Территории"},{"buildings","Здания"},{"bushes","Кусты"},{"grass","Пучки травы"},{"trees","Деревья"},{"2","Грунт"},{"5","Растительность"},{"6","Здания"},{"9","Вода"},{"7","Шум"},{"1","Прочее"},{"train","Обучение"},{"validation","Проверка"}};
        report.SuspendLayout();
        while(report.Controls.Count>0)report.Controls[0].Dispose();
        int y=0;
        foreach(string group in new[]{"presets","objects","classes","splits"}){
            TextAt(report,labels[group],0,y,368,11,true).ForeColor=teal;y+=32;
            var counts=(Map)s[group];
            double sum=Math.Max(1,counts.Values.Sum(v=>Convert.ToDouble(v)));
            foreach(var pair in counts.OrderByDescending(x=>Convert.ToDouble(x.Value))){
                var title=group=="presets"?names[pair.Key]:labels[pair.Key];
                double share=Convert.ToDouble(pair.Value)/sum;
                TextAt(report,title,0,y,209);
                TextAt(report,String.Format("{0:N0}    {1:P1}",pair.Value,share),209,y,164).TextAlign=ContentAlignment.MiddleRight;
                y+=29;
                var track=Put(report,new Panel{BackColor=Color.FromArgb(225,236,238)},0,y,373,4);
                if(share>0)Put(track,new Panel{BackColor=teal},0,0,Math.Max(1,(int)(373*share)),4);
                y+=9;
            }
            y+=9;
        }
        report.ResumeLayout();
    }
    async void Run(object sender,EventArgs args){
        if(job!=null){
            if(launch.Enabled && !job.HasExited){job.StandardInput.WriteLine("cancel");launch.Enabled=false;}
            return;
        }
        string dir=Path.Combine(output,"dataset-"+DateTime.Now.ToString("yyyyMMdd-HHmmss-fff"));
        try{
            progress.Maximum=expected;progress.Value=0;cancelled=false;
            job=Worker(presets,"- \""+dir+"\"");
            job.Start();
            settings.Enabled=false;launch.Text="Остановить после кадра";
            destination.Text=dir;metric.Text="Подготовка территории…";
            while(report.Controls.Count>0)report.Controls[0].Dispose();
            var errors=job.StandardError.ReadToEndAsync();
            job.StandardInput.WriteLine(Plan());
            string line;
            while((line=await job.StandardOutput.ReadLineAsync())!=null)Render(line);
            string err=await errors;
            job.WaitForExit();
            if(job.ExitCode!=0)throw new Exception(err);
            state.Text=(cancelled?"Остановлено":"Готово")+"   •   "+progress.Value+" снимков";
        }catch(Exception ex){state.Text="Ошибка генерации";MessageBox.Show(this,ex.Message,Text);}
        finally{if(job!=null)job.Dispose();job=null;settings.Enabled=true;launch.Text="Запустить генерацию";launch.Enabled=true;}
    }
    Runner(){
        Text="LiDAR Dataset Runner";Icon=Icon.ExtractAssociatedIcon(Application.ExecutablePath);
        Font=new Font("Segoe UI",10);BackColor=Color.FromArgb(237,243,245);ForeColor=ink;
        AutoScaleMode=AutoScaleMode.Dpi;AutoScaleDimensions=new SizeF(96,96);
        ClientSize=new Size(1050,790);StartPosition=FormStartPosition.CenterScreen;AutoScroll=true;
        TextAt(this,"LiDAR   /   Dataset Runner",20,10,560,17,true);
        settings=Put(this,new Panel{BackColor=Color.White,AutoScroll=true},18,60,565,708);
        ActionAt(settings,"Папка пресетов",16,12,153,delegate{Choose(true);});
        presetPath=TextAt(settings,"",178,14,337);
        TextAt(settings,"01   Территории и веса",16,56,270,12,true);
        ActionAt(settings,"Поровну",311,53,97,delegate{foreach(var f in weights.Values)f.Value=1;});
        ActionAt(settings,"Сбросить",416,53,102,delegate{foreach(var f in weights.Values)f.Value=0;});
        list=Put(settings,new Panel{AutoScroll=true,BackColor=BackColor},16,94,503,128);
        TextAt(settings,"02   Параметры генерации",16,229,490,12,true);
        Field("terrains","Территорий",0,5,1000000,0,1);Field("validation","Проверка, %",1,20,99);
        Field("seed","Seed",2,42,Int32.MaxValue);Field("frames","Кадров в проходе",3,5,10000,0,1);
        Field("density","Точек / м²",4,4,10000,2,0.01M);Field("step","Шаг на 10 м, м",5,0.25M,100,3,0.001M);
        Field("hfov","FOV по ширине, °",6,90,179,0,1);Field("vfov","По высоте, °",7,70,179,0,1);
        Field("noise","Шум, %",8,0.4M,100,2);Field("extent","Отклонение, м",9,1.2M,100,2);
        Field("budget","Лучи / кадр, до",10,250000,8000000,0,1);Field("voxel","Воксель, м",11,0.1M,10,2);
        Field("transmission","Просветы крон, %",12,28,100);
        shots["studio"]=Number(settings,"Маршрут Studio",276,470,245,0,100);
        shots["studio"].Enabled=false;
        var import=ActionAt(this,"Импорт из Studio",850,12,180,delegate{ImportStudio();});
        settings.EnabledChanged+=delegate{import.Enabled=settings.Enabled;};
        TextAt(settings,"03   Снимки на территорию",16,502,490,12,true);
        string[] titles={"Один ракурс","Сфера 360°","Безье","Ломаная","Орбита","Прямая","Сферы с воздуха","Штативы 1,7 м"};
        int ix=0;
        foreach(var id in new[]{"single","sphere","bezier","polyline","orbit","line","stations","ground"}){
            shots[id]=Number(settings,titles[ix],16+260*(ix%2),536+32*(ix/2),245,ix==0||ix==2?1:0,100);
            ix++;
        }
        rays=Toggle("Лучи",16,120);automatic=Toggle("Автошаг",151,150);fitted=Toggle("Авто-FOV",322,170);
        EventHandler modes=delegate{
            fields["density"].Enabled=automatic.Checked;fields["step"].Enabled=!automatic.Checked;
            fields["hfov"].Enabled=fields["vfov"].Enabled=!fitted.Checked;
            fields["budget"].Enabled=fields["voxel"].Enabled=rays.Checked;
        };
        rays.CheckedChanged+=modes;automatic.CheckedChanged+=modes;fitted.CheckedChanged+=modes;modes(null,null);
        var right=Put(this,new Panel{BackColor=Color.White},599,60,432,708);
        state=TextAt(right,"",16,13,402,10,true);
        progress=Put(right,new ProgressBar(),16,51,399,9);
        metric=TextAt(right,"Распределения появятся после первого снимка",16,69,399);
        report=Put(right,new Panel{AutoScroll=true},16,110,406,455);
        var choose=ActionAt(right,"Папка результата",16,576,170,delegate{Choose(false);});
        settings.EnabledChanged+=delegate{choose.Enabled=settings.Enabled;};
        destination=TextAt(right,output,16,612,395);
        launch=ActionAt(right,"Запустить генерацию",16,653,399,Run);
        FormClosing+=delegate(object o,FormClosingEventArgs e){if(job!=null){e.Cancel=true;Run(null,null);}};
        LoadCatalog(presets);
    }
    [STAThread] static void Main(string[] args){
        Application.EnableVisualStyles();
        var window=new Runner();
        if(args.Length==3&&args[0]=="--import-check"){
            window.ApplyStudio(args[1]);
            File.WriteAllText(args[2],window.Plan(),new UTF8Encoding(false));
            return;
        }
        if(args.Length>0&&args[0]=="--smoke"){
            window.ShowInTaskbar=false;window.Opacity=0;
            window.output=args[1];
            window.fields["terrains"].Value=2;
            window.fields["budget"].Value=10000;
            window.fields["frames"].Value=2;
            window.shots["ground"].Value=1;
            window.Show();
            window.launch.PerformClick();
            while(window.job!=null){Application.DoEvents();System.Threading.Thread.Sleep(20);}
            if(window.progress.Value!=6)Environment.ExitCode=2;
            return;
        }
        if(args.Length>0&&args[0]=="--check"){
            if(window.weights.Count==0)throw new Exception(window.state.Text);
            File.WriteAllText(args[1],window.Plan(),new UTF8Encoding(false));
            window.ShowInTaskbar=false;
            window.Opacity=0;
            window.Show();
            window.Render(File.ReadAllText(args[2]));
            Application.DoEvents();
            using (var image = new Bitmap(window.Width,window.Height)) {
                window.DrawToBitmap(image,new Rectangle(Point.Empty,image.Size));
                image.Save(args[1]+".png",System.Drawing.Imaging.ImageFormat.Png);
            }
            return;
        }
        Application.Run(window);
    }
}
