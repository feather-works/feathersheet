' Última linha por Cells(Rows.Count, "A").End(xlUp), Range("A" & i), Trim/UCase na limpeza e ClearContents.
'@dados A1 = Nome
'@dados A2 =   ana  
'@dados A3 = bia
'@dados A4 =  caio
'@dados B1 = lixo
'@espera A2 = ANA
'@espera A4 = CAIO
'@espera C1 = 4
'@espera B1 = 
Sub Teste()
    Dim ultima As Long, i As Long
    ultima = Cells(Rows.Count, "A").End(xlUp).Row
    For i = 2 To ultima
        Range("A" & i).Value = UCase(Trim(Range("A" & i).Value))
    Next i
    Range("C1").Value = ultima
    Range("B1").ClearContents
End Sub
