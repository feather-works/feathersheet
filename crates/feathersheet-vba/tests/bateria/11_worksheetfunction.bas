' WorksheetFunction: Sum, Max, Average, CountIf, SumIf, VLookup e Match.
'@dados A1 = Ana | 10
'@dados A2 = Bia | 30
'@dados A3 = Caio | 20
'@dados A4 = Bia | 5
'@espera D1 = 65
'@espera D2 = 30
'@espera D3 = 16.25
'@espera D4 = 2
'@espera D5 = 35
'@espera D6 = 20
'@espera D7 = 3
'@espera D8 = 5
Sub Teste()
    Dim wf As WorksheetFunction
    Set wf = Application.WorksheetFunction
    Range("D1").Value = wf.Sum(Range("B1:B4"))
    Range("D2").Value = wf.Max(Range("B1:B4"))
    Range("D3").Value = Application.WorksheetFunction.Average(Range("B1:B4"))
    Range("D4").Value = wf.CountIf(Range("B1:B4"), ">10")
    Range("D5").Value = wf.SumIf(Range("A1:A4"), "Bia", Range("B1:B4"))
    Range("D6").Value = wf.VLookup("Caio", Range("A1:B4"), 2, False)
    Range("D7").Value = wf.Match("Caio", Range("A1:A4"), 0)
    Range("D8").Value = Application.Min(Range("B1:B4"))
End Sub
